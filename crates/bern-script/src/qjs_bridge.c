#include "quickjs.h"

#include <stdint.h>
#include <stdlib.h>
#include <string.h>

/* Eval / poll status codes returned to Rust. */
#define BERN_QJS_OK 0
#define BERN_QJS_ERR 1
#define BERN_QJS_PENDING 2

/* Default execution guards per context. */
#define BERN_QJS_MEMORY_LIMIT (64u * 1024u * 1024u)
#define BERN_QJS_STACK_LIMIT (512u * 1024u)
#define BERN_QJS_MAX_INTERRUPT_TICKS 200u

typedef struct {
    uint64_t id;
    JSValue promise;
} BernPendingPromise;

/* Rust callback invoked synchronously when JS calls bern.cli(...).
 * Returns NULL if dispatched asynchronously, or a heap-allocated (via bern_qjs_alloc_err_buf /
 * freed by callback's own free fn? Simpler: writes JSON error into out_buf). */
typedef int (*BernCliStartFn)(
    void *user_data,
    uint64_t call_id,
    const char *input_json,
    size_t input_len,
    char *err_buf,
    size_t err_buf_cap
);

typedef struct {
    JSRuntime *rt;
    JSContext *ctx;
    JSValue settle_fn;
    BernCliStartFn cli_start;
    void *cli_user_data;
    uint32_t interrupt_ticks;
    uint32_t max_interrupt_ticks;
#ifdef BERN_AGENT_SANDBOX
    int (*cancelled)(const void *);
    const void *cancel_state;
#endif
    uint64_t next_eval_id;
    BernPendingPromise *pending;
    size_t pending_len;
    size_t pending_cap;
} BernQjs;

static char *dup_bytes(const char *src, size_t len) {
    char *out = (char *)malloc(len + 1);
    if (!out) {
        return NULL;
    }
    if (len > 0 && src) {
        memcpy(out, src, len);
    }
    out[len] = '\0';
    return out;
}

static char *dup_cstr(const char *src) {
    if (!src) {
        return dup_bytes("", 0);
    }
    return dup_bytes(src, strlen(src));
}

void bern_qjs_free_str(char *s) {
    free(s);
}

static int interrupt_handler(JSContext *ctx, void *opaque) {
    (void)ctx;
    BernQjs *qjs = (BernQjs *)opaque;
    if (!qjs || qjs->max_interrupt_ticks == 0) {
        return 0;
    }
#ifdef BERN_AGENT_SANDBOX
    if (qjs->cancelled && qjs->cancelled(qjs->cancel_state)) return 1;
#endif
    if (qjs->interrupt_ticks >= qjs->max_interrupt_ticks) {
        return 1;
    }
    qjs->interrupt_ticks += 1;
    return 0;
}

static char *value_to_error_string(JSContext *ctx, JSValueConst val) {
    const char *str = JS_ToCString(ctx, val);
    if (str) {
        char *out = dup_cstr(str);
        JS_FreeCString(ctx, str);
        return out;
    }
    return dup_cstr("JavaScript exception");
}

static int value_to_json_string(JSContext *ctx, JSValueConst val, char **out_str) {
    if (JS_IsUndefined(val)) {
        *out_str = dup_cstr("null");
        return BERN_QJS_OK;
    }
    JSValue json = JS_JSONStringify(ctx, val, JS_UNDEFINED, JS_UNDEFINED);
    if (JS_IsException(json)) {
        JSValue exc = JS_GetException(ctx);
        *out_str = value_to_error_string(ctx, exc);
        JS_FreeValue(ctx, exc);
        return BERN_QJS_ERR;
    }
    if (JS_IsUndefined(json)) {
        JS_FreeValue(ctx, json);
        *out_str = dup_cstr("null");
        return BERN_QJS_OK;
    }
    size_t len = 0;
    const char *cstr = JS_ToCStringLen(ctx, &len, json);
    if (!cstr) {
        JS_FreeValue(ctx, json);
        JSValue exc = JS_GetException(ctx);
        *out_str = value_to_error_string(ctx, exc);
        JS_FreeValue(ctx, exc);
        return BERN_QJS_ERR;
    }
    *out_str = dup_bytes(cstr, len);
    JS_FreeCString(ctx, cstr);
    JS_FreeValue(ctx, json);
    return BERN_QJS_OK;
}

static int drain_jobs(BernQjs *qjs, char **out_err) {
    JSContext *job_ctx = NULL;
#ifdef BERN_AGENT_SANDBOX
    for (unsigned jobs = 0;; jobs++) {
        if (qjs->cancelled && (jobs >= 65536 || qjs->cancelled(qjs->cancel_state))) { if (out_err) *out_err = dup_cstr("job budget exceeded"); return BERN_QJS_ERR; }
#else
    for (;;) {
#endif
        int rc = JS_ExecutePendingJob(qjs->rt, &job_ctx);
        if (rc == 0) {
            return BERN_QJS_OK;
        }
        if (rc < 0) {
            JSContext *err_ctx = job_ctx ? job_ctx : qjs->ctx;
            JSValue exc = JS_GetException(err_ctx);
            if (out_err && !*out_err) {
                *out_err = value_to_error_string(err_ctx, exc);
            }
            JS_FreeValue(err_ctx, exc);
            return BERN_QJS_ERR;
        }
    }
}

static JSValue native_cli_start(
    JSContext *ctx,
    JSValueConst this_val,
    int argc,
    JSValueConst *argv
) {
    (void)this_val;
    BernQjs *qjs = (BernQjs *)JS_GetContextOpaque(ctx);
    if (!qjs || !qjs->cli_start || argc < 2) {
        return JS_NewString(ctx, "{\"code\":\"cli_unavailable\",\"message\":\"CLI host is not installed\"}");
    }
    int64_t call_id_signed = 0;
    if (JS_ToInt64(ctx, &call_id_signed, argv[0]) < 0 || call_id_signed < 0) {
        return JS_NewString(ctx, "{\"code\":\"invalid_params\",\"message\":\"invalid CLI call id\"}");
    }
    size_t input_len = 0;
    const char *input_json = JS_ToCStringLen(ctx, &input_len, argv[1]);
    if (!input_json) {
        return JS_NewString(ctx, "{\"code\":\"invalid_params\",\"message\":\"failed to encode CLI input\"}");
    }

    char err_buf[1024];
    err_buf[0] = '\0';
    int rc = qjs->cli_start(
        qjs->cli_user_data,
        (uint64_t)call_id_signed,
        input_json,
        input_len,
        err_buf,
        sizeof(err_buf)
    );
    JS_FreeCString(ctx, input_json);

    if (rc == 0) {
        return JS_NULL;
    }
    if (err_buf[0] == '\0') {
        return JS_NewString(ctx, "{\"code\":\"cli_error\",\"message\":\"CLI dispatch failed\"}");
    }
    return JS_NewString(ctx, err_buf);
}

static int store_pending_promise(BernQjs *qjs, JSValue promise, uint64_t *out_id) {
    if (qjs->pending_len == qjs->pending_cap) {
        size_t new_cap = qjs->pending_cap == 0 ? 8 : qjs->pending_cap * 2;
        BernPendingPromise *next = (BernPendingPromise *)realloc(
            qjs->pending,
            new_cap * sizeof(BernPendingPromise)
        );
        if (!next) {
            JS_FreeValue(qjs->ctx, promise);
            return -1;
        }
        qjs->pending = next;
        qjs->pending_cap = new_cap;
    }
    uint64_t id = qjs->next_eval_id++;
    qjs->pending[qjs->pending_len].id = id;
    qjs->pending[qjs->pending_len].promise = promise;
    qjs->pending_len += 1;
    *out_id = id;
    return 0;
}

BernQjs *bern_qjs_new_with_limits(
    const char *bootstrap_src,
    size_t bootstrap_len,
    BernCliStartFn cli_start,
    void *cli_user_data,
    size_t memory_limit,
    size_t stack_limit,
    uint32_t max_interrupt_ticks,
    char **out_err
) {
    if (out_err) {
        *out_err = NULL;
    }
    BernQjs *qjs = (BernQjs *)calloc(1, sizeof(BernQjs));
    if (!qjs) {
        if (out_err) *out_err = dup_cstr("out of memory");
        return NULL;
    }

    qjs->rt = JS_NewRuntime();
    if (!qjs->rt) {
        free(qjs);
        if (out_err) *out_err = dup_cstr("failed to create QuickJS runtime");
        return NULL;
    }

    size_t effective_memory = memory_limit > 0 ? memory_limit : (size_t)BERN_QJS_MEMORY_LIMIT;
    size_t effective_stack = stack_limit > 0 ? stack_limit : (size_t)BERN_QJS_STACK_LIMIT;
    uint32_t effective_ticks = max_interrupt_ticks > 0
        ? max_interrupt_ticks
        : (uint32_t)BERN_QJS_MAX_INTERRUPT_TICKS;

    JS_SetMemoryLimit(qjs->rt, effective_memory);
    JS_SetMaxStackSize(qjs->rt, effective_stack);
    qjs->max_interrupt_ticks = effective_ticks;
    JS_SetInterruptHandler(qjs->rt, interrupt_handler, qjs);

    qjs->ctx = JS_NewContext(qjs->rt);
    if (!qjs->ctx) {
        JS_FreeRuntime(qjs->rt);
        free(qjs);
        if (out_err) *out_err = dup_cstr("failed to create QuickJS context");
        return NULL;
    }

    qjs->settle_fn = JS_UNDEFINED;
    qjs->cli_start = cli_start;
    qjs->cli_user_data = cli_user_data;
    qjs->next_eval_id = 1;
    JS_SetContextOpaque(qjs->ctx, qjs);

    /* Evaluate bootstrap IIFE to install globalThis.bern and capture private settle fn. */
    qjs->interrupt_ticks = 0;
    JSValue factory = JS_Eval(
        qjs->ctx,
        bootstrap_src,
        bootstrap_len,
        "<bern-bootstrap>",
        JS_EVAL_TYPE_GLOBAL
    );
    if (JS_IsException(factory)) {
        JSValue exc = JS_GetException(qjs->ctx);
        if (out_err) *out_err = value_to_error_string(qjs->ctx, exc);
        JS_FreeValue(qjs->ctx, exc);
        JS_FreeContext(qjs->ctx);
        JS_FreeRuntime(qjs->rt);
        free(qjs);
        return NULL;
    }

    JSValue start_fn = JS_NewCFunction(qjs->ctx, native_cli_start, "nativeStart", 2);
    JSValue settle_fn = JS_Call(qjs->ctx, factory, JS_UNDEFINED, 1, &start_fn);
    JS_FreeValue(qjs->ctx, start_fn);
    JS_FreeValue(qjs->ctx, factory);

    if (JS_IsException(settle_fn) || !JS_IsFunction(qjs->ctx, settle_fn)) {
        if (JS_IsException(settle_fn)) {
            JSValue exc = JS_GetException(qjs->ctx);
            if (out_err) *out_err = value_to_error_string(qjs->ctx, exc);
            JS_FreeValue(qjs->ctx, exc);
        } else {
            JS_FreeValue(qjs->ctx, settle_fn);
            if (out_err) *out_err = dup_cstr("bootstrap did not return settle function");
        }
        JS_FreeContext(qjs->ctx);
        JS_FreeRuntime(qjs->rt);
        free(qjs);
        return NULL;
    }

    qjs->settle_fn = settle_fn;
    return qjs;
}

BernQjs *bern_qjs_new(
    const char *bootstrap_src,
    size_t bootstrap_len,
    BernCliStartFn cli_start,
    void *cli_user_data,
    char **out_err
) {
    return bern_qjs_new_with_limits(
        bootstrap_src,
        bootstrap_len,
        cli_start,
        cli_user_data,
        BERN_QJS_MEMORY_LIMIT,
        BERN_QJS_STACK_LIMIT,
        BERN_QJS_MAX_INTERRUPT_TICKS,
        out_err
    );
}

void bern_qjs_free(BernQjs *qjs) {
    if (!qjs) {
        return;
    }
    for (size_t i = 0; i < qjs->pending_len; i++) {
        JS_FreeValue(qjs->ctx, qjs->pending[i].promise);
    }
    free(qjs->pending);
    qjs->pending = NULL;
    qjs->pending_len = 0;
    qjs->pending_cap = 0;

    if (!JS_IsUndefined(qjs->settle_fn)) {
        JS_FreeValue(qjs->ctx, qjs->settle_fn);
        qjs->settle_fn = JS_UNDEFINED;
    }
    if (qjs->ctx) {
        JS_FreeContext(qjs->ctx);
        qjs->ctx = NULL;
    }
    if (qjs->rt) {
        JS_FreeRuntime(qjs->rt);
        qjs->rt = NULL;
    }
    free(qjs);
}

int bern_qjs_eval(
    BernQjs *qjs,
    const char *source,
    size_t source_len,
#ifdef BERN_AGENT_SANDBOX
    int module,
#endif
    char **out_str,
    uint64_t *out_eval_id
) {
    *out_str = NULL;
    *out_eval_id = 0;

    qjs->interrupt_ticks = 0;
    JS_UpdateStackTop(qjs->rt);
    JSValue val;
#ifdef BERN_AGENT_SANDBOX
    if (module) {
        JSValue compiled = JS_Eval(qjs->ctx, source, source_len, "<plugin>", JS_EVAL_TYPE_MODULE | JS_EVAL_FLAG_COMPILE_ONLY);
        if (JS_IsException(compiled)) {
            val = compiled;
        } else {
            JSModuleDef *def = JS_VALUE_GET_PTR(compiled);
            val = JS_EvalFunction(qjs->ctx, compiled);
            if (!JS_IsException(val)) {
                char *error = NULL;
                if (drain_jobs(qjs, &error) != BERN_QJS_OK) {
                    JS_FreeValue(qjs->ctx, val);
                    *out_str = error;
                    return BERN_QJS_ERR;
                }
                JSPromiseStateEnum state = JS_PromiseState(qjs->ctx, val);
                if (state == JS_PROMISE_REJECTED) {
                    JSValue reason = JS_PromiseResult(qjs->ctx, val);
                    *out_str = value_to_error_string(qjs->ctx, reason);
                    JS_FreeValue(qjs->ctx, reason);
                    JS_FreeValue(qjs->ctx, val);
                    return BERN_QJS_ERR;
                }
                JS_FreeValue(qjs->ctx, val);
                if (state == JS_PROMISE_PENDING) {
                    *out_str = dup_cstr("plugin initialization must finish synchronously");
                    return BERN_QJS_ERR;
                }
                JSValue ns = JS_GetModuleNamespace(qjs->ctx, def);
                JSValue run = JS_GetPropertyStr(qjs->ctx, ns, "run");
                JS_FreeValue(qjs->ctx, ns);
                if (!JS_IsFunction(qjs->ctx, run)) {
                    JS_FreeValue(qjs->ctx, run);
                    *out_str = dup_cstr("plugin must export a run function");
                    return BERN_QJS_ERR;
                }
                JSValue global = JS_GetGlobalObject(qjs->ctx);
                int set = JS_DefinePropertyValueStr(qjs->ctx, global, "__bernPluginRun", run, JS_PROP_THROW);
                JS_FreeValue(qjs->ctx, global);
                val = set < 0 ? JS_EXCEPTION : JS_UNDEFINED;
            }
        }
    } else
#endif
    {
        val = JS_Eval(qjs->ctx, source, source_len, "<bern>", JS_EVAL_TYPE_GLOBAL);
    }
    if (JS_IsException(val)) {
        JSValue exc = JS_GetException(qjs->ctx);
        *out_str = value_to_error_string(qjs->ctx, exc);
        JS_FreeValue(qjs->ctx, exc);
        return BERN_QJS_ERR;
    }

    char *job_err = NULL;
    if (drain_jobs(qjs, &job_err) != BERN_QJS_OK) {
        JS_FreeValue(qjs->ctx, val);
        *out_str = job_err ? job_err : dup_cstr("JavaScript job error");
        return BERN_QJS_ERR;
    }

    JSPromiseStateEnum pstate = JS_PromiseState(qjs->ctx, val);
    if (pstate == JS_PROMISE_NOT_A_PROMISE) {
        int rc = value_to_json_string(qjs->ctx, val, out_str);
        JS_FreeValue(qjs->ctx, val);
        return rc;
    }

    JS_PromiseMarkAsHandled(qjs->ctx, val);

    if (pstate == JS_PROMISE_FULFILLED) {
        JSValue res = JS_PromiseResult(qjs->ctx, val);
        JS_FreeValue(qjs->ctx, val);
        int rc = value_to_json_string(qjs->ctx, res, out_str);
        JS_FreeValue(qjs->ctx, res);
        return rc;
    }

    if (pstate == JS_PROMISE_REJECTED) {
        JSValue err = JS_PromiseResult(qjs->ctx, val);
        JS_FreeValue(qjs->ctx, val);
        *out_str = value_to_error_string(qjs->ctx, err);
        JS_FreeValue(qjs->ctx, err);
        return BERN_QJS_ERR;
    }

    /* JS_PROMISE_PENDING */
    if (store_pending_promise(qjs, val, out_eval_id) != 0) {
        *out_str = dup_cstr("out of memory tracking pending promise");
        return BERN_QJS_ERR;
    }
    return BERN_QJS_PENDING;
}

void bern_qjs_settle_cli(
    BernQjs *qjs,
    uint64_t call_id,
    int is_ok,
    const char *payload_json,
    size_t payload_len,
    const char *err_code,
    const char *err_msg
) {
    qjs->interrupt_ticks = 0;
    JS_UpdateStackTop(qjs->rt);

    JSValue args[5];
    args[0] = JS_NewInt64(qjs->ctx, (int64_t)call_id);
    args[1] = JS_NewBool(qjs->ctx, is_ok != 0);
    args[2] = payload_json ? JS_NewStringLen(qjs->ctx, payload_json, payload_len) : JS_NULL;
    args[3] = err_code ? JS_NewString(qjs->ctx, err_code) : JS_NULL;
    args[4] = err_msg ? JS_NewString(qjs->ctx, err_msg) : JS_NULL;

    JSValue ret = JS_Call(qjs->ctx, qjs->settle_fn, JS_UNDEFINED, 5, args);
    for (int i = 0; i < 5; i++) {
        JS_FreeValue(qjs->ctx, args[i]);
    }
    if (JS_IsException(ret)) {
        JSValue exc = JS_GetException(qjs->ctx);
        JS_FreeValue(qjs->ctx, exc);
    } else {
        JS_FreeValue(qjs->ctx, ret);
    }

    char *ignored_err = NULL;
    drain_jobs(qjs, &ignored_err);
    free(ignored_err);
}

int bern_qjs_poll_eval(BernQjs *qjs, uint64_t eval_id, char **out_str) {
    *out_str = NULL;
    for (size_t i = 0; i < qjs->pending_len; i++) {
        if (qjs->pending[i].id != eval_id) {
            continue;
        }
        JSValue val = qjs->pending[i].promise;
        JSPromiseStateEnum pstate = JS_PromiseState(qjs->ctx, val);
        if (pstate == JS_PROMISE_PENDING) {
            return BERN_QJS_PENDING;
        }

        /* Remove from pending array before freeing/converting. */
        qjs->pending[i] = qjs->pending[qjs->pending_len - 1];
        qjs->pending_len -= 1;

        if (pstate == JS_PROMISE_FULFILLED) {
            JSValue res = JS_PromiseResult(qjs->ctx, val);
            JS_FreeValue(qjs->ctx, val);
            int rc = value_to_json_string(qjs->ctx, res, out_str);
            JS_FreeValue(qjs->ctx, res);
            return rc;
        }

        JSValue err = JS_PromiseResult(qjs->ctx, val);
        JS_FreeValue(qjs->ctx, val);
        *out_str = value_to_error_string(qjs->ctx, err);
        JS_FreeValue(qjs->ctx, err);
        return BERN_QJS_ERR;
    }

    *out_str = dup_cstr("unknown pending evaluation handle");
    return BERN_QJS_ERR;
}

void bern_qjs_drop_eval(BernQjs *qjs, uint64_t eval_id) {
    for (size_t i = 0; i < qjs->pending_len; i++) {
        if (qjs->pending[i].id == eval_id) {
            JS_FreeValue(qjs->ctx, qjs->pending[i].promise);
            qjs->pending[i] = qjs->pending[qjs->pending_len - 1];
            qjs->pending_len -= 1;
            return;
        }
    }
}

void bern_qjs_gc(BernQjs *qjs) {
    if (qjs && qjs->rt) {
        JS_RunGC(qjs->rt);
    }
}

#ifdef BERN_AGENT_SANDBOX
void bern_qjs_set_cancel(BernQjs *qjs, int (*cancelled)(const void *), const void *state) {
    qjs->cancelled = cancelled;
    qjs->cancel_state = state;
}
#endif
