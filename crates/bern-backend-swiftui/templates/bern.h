// Bern in-process bridge. Generated build input; do not edit.
//
// Values cross this boundary in Bern's compact binary layout, typed on both
// sides by generated code. Callbacks may run on any thread.

#ifndef BERN_H
#define BERN_H

#include <stddef.h>
#include <stdint.h>

typedef struct BernApp BernApp;
typedef struct BernSvgPlayer BernSvgPlayer;

typedef struct {
    uint8_t *ptr;
    size_t len;
    size_t capacity;
} BernBuffer;

typedef struct {
    void *context;
    void (*on_state)(void *context, const uint8_t *bytes, size_t len);
    void (*on_reply)(void *context, uint64_t token, const uint8_t *bytes, size_t len);
    void (*on_session_request)(void *context, uint64_t request, const uint8_t *bytes, size_t len);
    void (*on_media_request)(void *context, const uint8_t *bytes, size_t len);
    void (*on_media_state)(void *context, const uint8_t *bytes, size_t len);
    void (*on_query)(void *context, uint64_t subscription, const uint8_t *bytes, size_t len);
} BernCallbacks;

// Platform requests of the engine, such as `copy_text`: `request` gets the
// operation and two texts (UTF-8) and answers 0 when done, 2 when the user
// did not allow it. Call before `bern_app_start`; `request` may run on any
// thread.
typedef void (*BernPlatformReply)(void *reply_context, const uint8_t *bytes, size_t len);
void bern_platform_language(const uint8_t *tag, size_t len);
void bern_platform_install(void *context, int32_t (*request)(void *context, const uint8_t *operation, size_t operation_len, const uint8_t *first, size_t first_len, const uint8_t *second, size_t second_len));
void bern_platform_install_with_reply(void *context, int32_t (*request)(void *context, const uint8_t *operation, size_t operation_len, const uint8_t *first, size_t first_len, const uint8_t *second, size_t second_len, void *reply_context, BernPlatformReply reply));
// The system opened the application with the file at `url` (UTF-8), of a kind
// `[[app.opens]]` declares. May come before `bern_app_start`.
void bern_files_opened(const uint8_t *url, size_t len);
// Whether the engine serves `url` (`bern::files::serve`).
uint8_t bern_files_served(const uint8_t *url, size_t len);
// The bytes the engine serves at `url`, empty when there are none. Blocks until
// its stream ends. Release the buffer with `bern_buffer_free`.
BernBuffer bern_files_read(const uint8_t *url, size_t len);
// `resources`: UTF-8 path of the bundle directory holding the declared
// resource files, or NULL with length 0.
BernApp *bern_app_start(uint64_t fingerprint, const uint8_t *resources, size_t resources_len, BernCallbacks callbacks, BernBuffer *error);
// iOS only, before `bern_app_start`: whether windows other than settings
// are native windows, as where the app can open several (iPad).
void bern_app_native_windows(uint8_t native);
void bern_app_stop(BernApp *app);
BernBuffer bern_app_snapshot(BernApp *app);
BernBuffer bern_app_engine_id(BernApp *app);
BernBuffer bern_app_channel(BernApp *app);
void bern_app_dispatch(BernApp *app, uint32_t command, const uint8_t *params, size_t len, uint64_t token);
BernBuffer bern_window_opened(BernApp *app, uint32_t kind);
BernBuffer bern_window_opened_keyed(BernApp *app, uint32_t kind, const uint8_t *key_ptr, size_t key_len);
void bern_window_closed(BernApp *app, uint32_t kind, uint64_t generation);
// Presentation facts of a window instance; see `bern_window_facts` in bern-ffi.
uint64_t bern_window_facts(BernApp *app, uint32_t kind, uint64_t generation, uint8_t source, uint8_t visibility, uint8_t size, double x, double y, double width, double height, uint8_t focused, uint32_t actions);
BernBuffer bern_window_request_close(BernApp *app, uint32_t kind, uint64_t generation, uint8_t needs_confirmation, uint8_t can_save);
BernBuffer bern_window_confirm_close(BernApp *app, uint32_t kind, uint64_t generation, const uint8_t *bytes, size_t len);
BernBuffer bern_session_set(BernApp *app, uint32_t kind, uint64_t generation, uint32_t session, uint32_t field, const uint8_t *value, size_t len);
void bern_session_complete(BernApp *app, uint64_t request, const uint8_t *bytes, size_t len);
BernBuffer bern_query_open(BernApp *app, uint32_t kind, uint64_t generation, uint32_t query);
BernBuffer bern_query_request(BernApp *app, uint64_t subscription, const uint8_t *params, size_t len);
void bern_query_close(BernApp *app, uint64_t subscription);
BernBuffer bern_media_executor_attached(BernApp *app, const uint8_t *bytes, size_t len);
void bern_media_executor_detached(BernApp *app);
BernBuffer bern_media_snapshot(BernApp *app);
void bern_media_dispatch(BernApp *app, uint32_t command, const uint8_t *params, size_t len, uint64_t token);
BernBuffer bern_media_create(BernApp *app, const uint8_t *bytes, size_t len);
BernBuffer bern_media_bind(BernApp *app, const uint8_t *bytes, size_t len);
void bern_media_release(BernApp *app, const uint8_t *bytes, size_t len);
void bern_media_view(BernApp *app, const uint8_t *bytes, size_t len);
void bern_media_complete(BernApp *app, const uint8_t *bytes, size_t len);
void bern_media_event(BernApp *app, const uint8_t *bytes, size_t len);
// The application's media kernel; see `bern_media_kernel_attach` in bern-ffi.
BernBuffer bern_media_kernel_attach(BernApp *app, const uint8_t *bytes, size_t len);
void bern_media_surface_attach(BernApp *app, const uint8_t *bytes, size_t len);
void bern_media_surface_resize(BernApp *app, const uint8_t *bytes, size_t len);
void bern_media_surface_detach(BernApp *app, const uint8_t *bytes, size_t len);
void bern_media_surface_frame(BernApp *app, const uint8_t *view, size_t len, double now, double target);
uint8_t bern_svg_cached(const uint8_t *key, size_t key_len);
BernSvgPlayer *bern_svg_open(const uint8_t *key, size_t key_len, const uint8_t *data, size_t data_len);
void bern_svg_free(BernSvgPlayer *player);
uint8_t bern_svg_configure(BernSvgPlayer *player, uint8_t playing, double speed, double restart, uint8_t fit, uint8_t interactive, uint8_t dark, uint8_t reduced_motion, uint32_t text_rgba);
uint8_t bern_svg_pointer(BernSvgPlayer *player, uint8_t kind, float x, float y);
uint8_t bern_svg_render(BernSvgPlayer *player, double now_secs, uint32_t width_px, uint32_t height_px, uint8_t format);
const uint8_t *bern_svg_pixels_ptr(const BernSvgPlayer *player);
size_t bern_svg_pixels_len(const BernSvgPlayer *player);
void bern_buffer_free(BernBuffer buffer);
uint8_t bern_overlay_rect(const uint8_t *id, size_t len, double *x, double *y, double *w, double *h);
uint8_t bern_log_level(void);
void bern_log(uint8_t level, const uint8_t *target, size_t target_len, const uint8_t *message, size_t message_len);
void bern_global_shortcut_set_suspended(uint8_t suspended);

#endif
