/* Narrow ABI for a disposable browser Worker running our vendored QuickJS. */
#include "qjs_bridge.c"

__attribute__((import_module("bern"), import_name("cli")))
extern void worker_cli(uint32_t id, const char *input, size_t length);

static BernQjs *vm;
static char *result;
static uint64_t pending;
static unsigned started_calls;

static int start_cli(void *opaque, uint64_t id, const char *input, size_t len,
                     char *error, size_t capacity) {
    (void)opaque;
    if (++started_calls > 128 || len > 65536) {
        snprintf(error, capacity, "{\"code\":\"command_limit\",\"message\":\"Sandbox command budget exceeded\"}");
        return 1;
    }
    worker_cli((uint32_t)id, input, len);
    return 0;
}

static int active(const void *unused) { (void)unused; return 0; }

int sandbox_start(const char *bootstrap, size_t len) {
    vm = bern_qjs_new(bootstrap, len, start_cli, (void *)1, &result);
    if (vm) bern_qjs_set_cancel(vm, active, NULL);
    return vm ? 0 : 1;
}
int sandbox_eval(const char *source, size_t len, int module) {
    free(result); result = NULL;
    return bern_qjs_eval(vm, source, len, module, &result, &pending);
}
const char *sandbox_result(void) { return result; }
void sandbox_reply(uint32_t id, int ok, const char *json, size_t len, const char *code, const char *msg) {
    bern_qjs_settle_cli(vm, id, ok, json, len, code, msg);
}
int sandbox_poll(void) {
    free(result); result = NULL;
    return bern_qjs_poll_eval(vm, pending, &result);
}
