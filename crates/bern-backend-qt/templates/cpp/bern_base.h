// Bern runtime for Linux / Qt 6: values and their binary layout, reactive
// cells, localized text, the engine behind the in-process C interface, single
// instance activation, platform integration, and the media executor.
// Generated build input; do not edit.

#pragma once

#include <algorithm>
#include <array>
#include <atomic>
#include <charconv>
#include <chrono>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <deque>
#include <functional>
#include <initializer_list>
#include <map>
#include <memory>
#include <mutex>
#include <optional>
#include <set>
#include <span>
#include <stdexcept>
#include <string>
#include <string_view>
#include <tuple>
#include <unordered_map>
#include <unordered_set>
#include <utility>
#include <variant>
#include <vector>

#include <QByteArray>
#include <QColor>
#include <QImage>
#include <QString>
#include <QUrl>

// ---------------------------------------------------------------------------
// The in-process C interface of the engine (`bern_app`, linked statically).

extern "C" {
struct BernApp;

struct BernBuffer {
    uint8_t* ptr;
    size_t len;
    size_t capacity;
};

struct BernCallbacks {
    void* context;
    void (*on_state)(void*, uint8_t const*, size_t);
    void (*on_reply)(void*, uint64_t, uint8_t const*, size_t);
    void (*on_session_request)(void*, uint64_t, uint8_t const*, size_t);
    void (*on_media_request)(void*, uint8_t const*, size_t);
    void (*on_media_state)(void*, uint8_t const*, size_t);
    void (*on_query)(void*, uint64_t, uint8_t const*, size_t);
};

BernApp* bern_app_start(uint64_t fingerprint, uint8_t const* resources, size_t resources_len, BernCallbacks callbacks, BernBuffer* error);
void bern_app_stop(BernApp* app);
BernBuffer bern_app_snapshot(BernApp* app);
BernBuffer bern_app_engine_id(BernApp* app);
void bern_app_dispatch(BernApp* app, uint32_t command, uint8_t const* params, size_t len, uint64_t token);
BernBuffer bern_window_opened(BernApp* app, uint32_t kind);
BernBuffer bern_window_opened_keyed(BernApp* app, uint32_t kind, uint8_t const* key_ptr, size_t key_len);
void bern_window_closed(BernApp* app, uint32_t kind, uint64_t generation);
uint64_t bern_window_facts(BernApp* app, uint32_t kind, uint64_t generation, uint8_t source, uint8_t visibility, uint8_t size,
    double x, double y, double width, double height, uint8_t focused, uint32_t actions);
BernBuffer bern_window_request_close(BernApp* app, uint32_t kind, uint64_t generation, uint8_t needs_confirmation, uint8_t can_save);
BernBuffer bern_window_confirm_close(BernApp* app, uint32_t kind, uint64_t generation, uint8_t const* bytes, size_t len);
BernBuffer bern_session_set(BernApp* app, uint32_t kind, uint64_t generation, uint32_t session, uint32_t field, uint8_t const* value, size_t len);
void bern_session_complete(BernApp* app, uint64_t request, uint8_t const* bytes, size_t len);
BernBuffer bern_query_open(BernApp* app, uint32_t kind, uint64_t generation, uint32_t query);
BernBuffer bern_query_request(BernApp* app, uint64_t subscription, uint8_t const* params, size_t len);
void bern_query_close(BernApp* app, uint64_t subscription);
BernBuffer bern_media_executor_attached(BernApp* app, uint8_t const* bytes, size_t len);
void bern_media_executor_detached(BernApp* app);
BernBuffer bern_media_snapshot(BernApp* app);
void bern_media_dispatch(BernApp* app, uint32_t command, uint8_t const* params, size_t len, uint64_t token);
BernBuffer bern_media_create(BernApp* app, uint8_t const* bytes, size_t len);
BernBuffer bern_media_bind(BernApp* app, uint8_t const* bytes, size_t len);
void bern_media_release(BernApp* app, uint8_t const* bytes, size_t len);
void bern_media_view(BernApp* app, uint8_t const* bytes, size_t len);
void bern_media_complete(BernApp* app, uint8_t const* bytes, size_t len);
void bern_media_event(BernApp* app, uint8_t const* bytes, size_t len);
BernBuffer bern_media_kernel_attach(BernApp* app, uint8_t const* bytes, size_t len);
void bern_media_surface_attach(BernApp* app, uint8_t const* bytes, size_t len);
void bern_media_surface_resize(BernApp* app, uint8_t const* bytes, size_t len);
void bern_media_surface_detach(BernApp* app, uint8_t const* bytes, size_t len);
void bern_media_surface_frame(BernApp* app, uint8_t const* view, size_t len, double now, double target);
using BernFrameSinkCallback = void (*)(void* userdata, uint32_t width, uint32_t height, uint8_t const* pixels, size_t len);
uint64_t bern_media_frame_sink_register(BernFrameSinkCallback callback, void* userdata);
void bern_media_frame_sink_unregister(uint64_t id);
void bern_buffer_free(BernBuffer buffer);

/// Answer the engine's platform requests, such as `copy_text`, `copy_image`,
/// `has_clipboard_image`, `read_clipboard_image`, `system_fonts`,
/// `register_font`, `unregister_font`, `open_path` and `reveal_path`.
using BernPlatformReply = void (*)(void*, uint8_t const*, size_t);
void bern_platform_language(uint8_t const* tag, size_t len);
void bern_platform_install(void* context, int32_t (*request)(void*, uint8_t const*, size_t, uint8_t const*, size_t, uint8_t const*, size_t));
void bern_platform_install_with_reply(void* context, int32_t (*request)(void*, uint8_t const*, size_t, uint8_t const*, size_t, uint8_t const*, size_t, void*, BernPlatformReply));
uint8_t bern_overlay_rect(uint8_t const* id, size_t len, double* x, double* y, double* w, double* h);
intptr_t bern_overlay_window(uint8_t const* id, size_t len);
using BernOverlayShowFn = void (*)(uint8_t const* id, size_t id_len, uint8_t const* json, size_t json_len, void* ctx);
using BernOverlayHideFn = void (*)(uint8_t const* id, size_t id_len, void* ctx);
void bern_overlay_install_host(BernOverlayShowFn on_show, BernOverlayHideFn on_hide, void* ctx);
void bern_overlay_press(uint8_t const* id, size_t id_len, uint8_t const* button, size_t button_len);
uint8_t bern_overlay_saved_place(uint8_t const* id, size_t id_len, double* x, double* y);
void bern_overlay_save_place(uint8_t const* id, size_t id_len, double x, double y);
void bern_overlay_set_rect(uint8_t const* id, size_t id_len, uint8_t has_rect, double x, double y, double w, double h);

/// The system opened the application with the file at `url` (UTF-8), of a
/// kind `[[app.opens]]` declares.
void bern_files_opened(uint8_t const* url, size_t len);
/// Whether the engine serves `url` (`bern::files::serve`).
uint8_t bern_files_served(uint8_t const* url, size_t len);
/// The bytes the engine serves at `url`, empty when there are none. Blocks
/// until its stream ends.
BernBuffer bern_files_read(uint8_t const* url, size_t len);

/// An HDR picture decoded by Rust: RGBA rows in linear scRGB with straight
/// alpha, 1.0 at SDR white.
struct BernPicture {
    uint32_t width;
    uint32_t height;
    float peak;
    float* pixels;
    size_t len;
};

/// 0 not HDR, 1 PQ, 2 HLG, 3 a gain map.
uint32_t bern_picture_kind(uint8_t const* data, size_t len);
/// `headroom` (display peak over SDR white) decides how much of a gain map
/// applies; zero applies all of it.
bool bern_picture_decode(uint8_t const* data, size_t len, float headroom, BernPicture* out);
void bern_picture_free(BernPicture picture);

/// An animated WebP picture decoded by Rust: `frame_count` contiguous
/// premultiplied BGRA8 frames with per-frame display delays in milliseconds.
struct BernAnimatedPicture {
    uint32_t width;
    uint32_t height;
    uint32_t frame_count;
    uint8_t* pixels;
    size_t pixels_len;
    uint32_t* delays_ms;
    size_t delays_len;
};

bool bern_animated_webp_is(uint8_t const* data, size_t len);
bool bern_animated_webp_decode(uint8_t const* data, size_t len, uint32_t max_side, BernAnimatedPicture* out);
void bern_animated_webp_free(BernAnimatedPicture picture);

struct BernSvgPlayer;
uint8_t bern_svg_cached(uint8_t const* key, size_t key_len);
BernSvgPlayer* bern_svg_open(uint8_t const* key, size_t key_len, uint8_t const* data, size_t data_len);
void bern_svg_free(BernSvgPlayer* player);
uint8_t bern_svg_configure(BernSvgPlayer* player, uint8_t playing, double speed, double restart, uint8_t fit, uint8_t interactive, uint8_t dark, uint8_t reduced_motion, uint32_t text_rgba);
uint8_t bern_svg_pointer(BernSvgPlayer* player, uint8_t kind, float x, float y);
uint8_t bern_svg_render(BernSvgPlayer* player, double now_secs, uint32_t width_px, uint32_t height_px, uint8_t format);
uint8_t const* bern_svg_pixels_ptr(BernSvgPlayer const* player);
size_t bern_svg_pixels_len(BernSvgPlayer const* player);

uint64_t bern_trace_now();
uint32_t bern_trace_mask();
void bern_trace_ui(uint32_t kind, uint64_t key, uint64_t a, uint64_t b, uint64_t t0, uint64_t t1, uint8_t const* name, size_t name_len);
uint8_t bern_log_level();
void bern_log(uint8_t level, uint8_t const* target, size_t target_len, uint8_t const* message, size_t message_len);
void bern_global_shortcut_set_suspended(uint8_t suspended);
}

namespace bern {

using Bytes = std::vector<uint8_t>;

/// Text for Qt from UTF-8, and back.
inline QString Wide(std::string_view text) {
    return QString::fromUtf8(text.data(), static_cast<qsizetype>(text.size()));
}
inline std::string Utf8(QString const& text) {
    QByteArray encoded = text.toUtf8();
    return std::string(encoded.constData(), static_cast<size_t>(encoded.size()));
}

/// Write a diagnostic line to standard error.
void Report(std::string_view message);

// ---------------------------------------------------------------------------
// Values in Bern's binary layout.

struct Value;
using Values = std::vector<Value>;

/// A schema value. Texts are UTF-8; enum fields, record fields, list items
/// and the inner value of `Some` share one immutable list.
struct Value {
    enum class Kind : uint8_t { Unit, Bool, Int, Float, Text, Enum, Optional, Record, List };

    Kind kind = Kind::Unit;
    union {
        bool b;
        int64_t i = 0;
        double f;
        uint32_t variant;
    };
    /// Heap payload: `std::string const` when `kind == Kind::Text`, `Values const`
    /// for `Enum`/`Optional`/`Record`/`List`, and null for scalars or empty payloads.
    std::shared_ptr<void const> box;

    static Value Unit() { return {}; }
    static Value Bool(bool value) { Value v; v.kind = Kind::Bool; v.b = value; return v; }
    static Value Int(int64_t value) { Value v; v.kind = Kind::Int; v.i = value; return v; }
    static Value Float(double value) { Value v; v.kind = Kind::Float; v.f = value; return v; }
    static Value Text(std::string value) {
        Value v;
        v.kind = Kind::Text;
        if (!value.empty()) v.box = std::make_shared<std::string const>(std::move(value));
        return v;
    }
    static Value Enum(uint32_t index, Values fields = {}) {
        Value v;
        v.kind = Kind::Enum;
        v.variant = index;
        if (!fields.empty()) v.box = std::make_shared<Values const>(std::move(fields));
        return v;
    }
    static Value None() { Value v; v.kind = Kind::Optional; return v; }
    static Value Some(Value inner) {
        Value v;
        v.kind = Kind::Optional;
        v.box = std::make_shared<Values const>(Values{std::move(inner)});
        return v;
    }
    static Value Record(Values fields) {
        Value v;
        v.kind = Kind::Record;
        if (!fields.empty()) v.box = std::make_shared<Values const>(std::move(fields));
        return v;
    }
    static Value List(Values items) {
        Value v;
        v.kind = Kind::List;
        if (!items.empty()) v.box = std::make_shared<Values const>(std::move(items));
        return v;
    }

    Values const& Items() const;
    std::string const& Str() const;
    bool IsSome() const { return kind == Kind::Optional && box && !static_cast<Values const*>(box.get())->empty(); }

    bool operator==(Value const& other) const;
};
static_assert(sizeof(Value) <= 32, "bern::Value must remain <= 32 bytes");

/// A schema type.
struct BType {
    enum class Kind : uint8_t { Unit, Bool, Int, Float, Text, Enum, Record, Optional, List };

    Kind kind = Kind::Unit;
    std::string name;
    std::shared_ptr<BType const> inner;

    static BType Unit() { return {}; }
    static BType Bool() { BType t; t.kind = Kind::Bool; return t; }
    static BType Int() { BType t; t.kind = Kind::Int; return t; }
    static BType Float() { BType t; t.kind = Kind::Float; return t; }
    static BType Text() { BType t; t.kind = Kind::Text; return t; }
    static BType Enum(std::string name) { BType t; t.kind = Kind::Enum; t.name = std::move(name); return t; }
    static BType Record(std::string name) { BType t; t.kind = Kind::Record; t.name = std::move(name); return t; }
    static BType Optional(BType inner) { BType t; t.kind = Kind::Optional; t.inner = std::make_shared<BType const>(std::move(inner)); return t; }
    static BType List(BType inner) { BType t; t.kind = Kind::List; t.inner = std::make_shared<BType const>(std::move(inner)); return t; }
};

struct VariantDef {
    std::string name;
    std::vector<BType> fields;
    /// The fields its label shows: each placeholder name and field index.
    std::vector<std::pair<std::string, uint32_t>> shown;
};

/// Enum and record definitions by name.
struct TypeTable {
    std::unordered_map<std::string, std::vector<VariantDef>> enums;
    std::unordered_map<std::string, std::vector<BType>> records;

    TypeTable& Enum(std::string name, std::vector<VariantDef> variants) { enums[std::move(name)] = std::move(variants); return *this; }
    TypeTable& Record(std::string name, std::vector<BType> fields) { records[std::move(name)] = std::move(fields); return *this; }
};

struct DecodeError : std::runtime_error {
    using std::runtime_error::runtime_error;
};

struct Writer {
    Bytes bytes;

    void U8(uint8_t value) { bytes.push_back(value); }
    void U32(uint32_t value) { Raw(&value, sizeof value); }
    void U64(uint64_t value) { Raw(&value, sizeof value); }
    void I64(int64_t value) { Raw(&value, sizeof value); }
    void F64(double value) { Raw(&value, sizeof value); }
    void Text(std::string_view value) {
        U32(static_cast<uint32_t>(value.size()));
        bytes.insert(bytes.end(), value.begin(), value.end());
    }

private:
    void Raw(void const* data, size_t size) {
        auto first = static_cast<uint8_t const*>(data);
        bytes.insert(bytes.end(), first, first + size);
    }
};

struct Reader {
    std::span<uint8_t const> bytes;
    size_t position = 0;

    explicit Reader(std::span<uint8_t const> source) : bytes(source) {}

    bool AtEnd() const { return position == bytes.size(); }
    uint8_t U8() { return *Take(1); }
    uint32_t U32() { uint32_t v; std::memcpy(&v, Take(4), 4); return v; }
    uint64_t U64() { uint64_t v; std::memcpy(&v, Take(8), 8); return v; }
    int64_t I64() { int64_t v; std::memcpy(&v, Take(8), 8); return v; }
    double F64() { double v; std::memcpy(&v, Take(8), 8); return v; }
    std::string Text() {
        auto length = U32();
        auto data = Take(length);
        return std::string(reinterpret_cast<char const*>(data), length);
    }
    Bytes Rest() const { return Bytes(bytes.begin() + position, bytes.end()); }

private:
    uint8_t const* Take(size_t count) {
        if (position + count > bytes.size()) throw DecodeError("unexpected end of value");
        auto data = bytes.data() + position;
        position += count;
        return data;
    }
};

namespace Codec {
void Encode(Value const& value, BType const& type, TypeTable const& types, Writer& w);
Value Decode(BType const& type, TypeTable const& types, Reader& r);
Value DecodeStateField(BType const& type, bool keyed, Value const& current, TypeTable const& types, Reader& r);
Bytes ToBytes(Value const& value, BType const& type, TypeTable const& types);
}

/// Operations generated expressions use on schema values.
namespace R {
Value At(Value const& value, std::initializer_list<int> path);
inline bool Truthy(Value const& value) { return value.kind == Value::Kind::Bool && value.b; }
inline Value Not(Value const& value) { return Value::Bool(!Truthy(value)); }
/// `text` with `more` after it (`push_str`).
inline Value Append(Value const& text, Value const& more) { return Value::Text(text.Str() + more.Str()); }
/// `text` without its last character, a whole UTF-8 sequence (`pop`).
inline Value DropLast(Value const& value) {
    std::string text = value.Str();
    if (text.empty()) return Value::Text(std::move(text));
    size_t end = text.size() - 1;
    while (end > 0 && (static_cast<unsigned char>(text[end]) & 0xC0) == 0x80) --end;
    text.resize(end);
    return Value::Text(std::move(text));
}
/// `current + delta` on integer values (`add`).
inline Value AddInt(Value const& current, Value const& delta) {
    int64_t lhs = current.kind == Value::Kind::Int ? current.i : 0;
    int64_t rhs = delta.kind == Value::Kind::Int ? delta.i : 0;
    return Value::Int(static_cast<int64_t>(static_cast<uint64_t>(lhs) + static_cast<uint64_t>(rhs)));
}
Value Neg(Value const& value);
inline Value Eq(Value const& a, Value const& b) { return Value::Bool(a == b); }
inline Value Ne(Value const& a, Value const& b) { return Value::Bool(!(a == b)); }
Value Lt(Value const& a, Value const& b);
Value Le(Value const& a, Value const& b);
Value Gt(Value const& a, Value const& b);
Value Ge(Value const& a, Value const& b);
template <class F> Value And(Value const& a, F&& b) { return Value::Bool(Truthy(a) && Truthy(b())); }
template <class F> Value Or(Value const& a, F&& b) { return Value::Bool(Truthy(a) || Truthy(b())); }
template <class... F> Value Variant(uint32_t index, F&&... fields) { return Value::Enum(index, Values{std::forward<F>(fields)...}); }
/// The inner value of `Some`, or nothing for `None`.
std::optional<Value> Some(Value const& value);
/// Bern's basic, locale-independent number text, the same on every target.
std::string Number(double value);
QString Plain(Value const& value);
double AsDouble(Value const& value);
/// The numbers of a list of `i64` or `f64`.
std::vector<double> Numbers(Value const& value);
/// The URL of a `MediaSource`, optional or not.
std::optional<std::string> Url(Value const& value);
/// The name of an enum variant, from the catalog's types.
std::string VariantName(Value const& value, char const* enumName);
std::string AsText(Value const& value);
Values const& AsList(Value const& value);
std::optional<uint32_t> Tag(Value const& value);
Value Payload(Value const& value, int field);
std::string KeyText(Value const& value);
}

// ---------------------------------------------------------------------------
// Reactive cells, effects and scopes on the UI thread.

struct Effect;

struct Source {
    virtual ~Source() = default;
    virtual void Forget(Effect* effect) = 0;
};

struct Scope {
    std::vector<std::function<void()>> cleanups;
    std::vector<std::function<void()>> immediateCleanups;
    std::vector<std::weak_ptr<Effect>> effects;
    std::shared_ptr<bool> live;
    bool silenced = false;
    bool disposed = false;

    void OnDispose(std::function<void()> cleanup);
    void OnImmediateDispose(std::function<void()> cleanup);
    std::shared_ptr<bool> LiveToken();
    void Silence();
    void Dispose();
    /// Run up to `batch` deferred cleanups (LIFO); returns true when finished.
    bool DisposeSome(size_t batch);
    template <class F> void Run(F&& body);
    ~Scope() { Dispose(); }
};

struct Effect : std::enable_shared_from_this<Effect> {
    std::function<void()> body;
    std::vector<std::weak_ptr<Source>> sources;
    std::unique_ptr<Scope> inner;
    bool silenced = false;
    bool disposed = false;
    bool queued = false;

    void Schedule();
    void Run();
    void Silence();
    void Dispose();
};

namespace Reactive {
inline Effect* observer = nullptr;
inline Scope* current = nullptr;
inline int depth = 0;
inline int drainDepth = 0;
inline uint64_t drainEpoch = 0;
inline std::vector<std::shared_ptr<Effect>> queue;

/// Run `body` now and again whenever a cell it read changes, until the
/// current scope ends.
void Run(std::function<void()> body);
/// Register a cleanup with the current scope.
void OnCleanup(std::function<void()> cleanup);
/// Register a state-critical cleanup that runs synchronously on silence/close
/// before visual detachment or deferred teardown.
void OnImmediateCleanup(std::function<void()> cleanup);
void Drain();

/// Apply several changes and re-run each affected effect once afterwards.
template <class F> void Batch(F&& body) {
    ++depth;
    try { body(); } catch (...) { --depth; throw; }
    if (--depth == 0) Drain();
}

/// Read cells without recording dependencies.
template <class F> auto Untrack(F&& body) {
    auto saved = observer;
    observer = nullptr;
    struct Restore { Effect* saved; ~Restore() { observer = saved; } } restore{saved};
    return body();
}
}

template <class F> void Scope::Run(F&& body) {
    auto saved = Reactive::current;
    Reactive::current = this;
    struct Restore { Scope* saved; ~Restore() { Reactive::current = saved; } } restore{saved};
    body();
}

/// A value that effects can depend on. Copies share one state.
template <class T> class Cell {
    struct State : Source, std::enable_shared_from_this<State> {
        T value;
        std::vector<std::weak_ptr<Effect>> readers;
        explicit State(T initial) : value(std::move(initial)) {}
        void Forget(Effect* effect) override {
            std::erase_if(readers, [effect](auto const& reader) {
                auto locked = reader.lock();
                return !locked || locked.get() == effect;
            });
        }
    };
    std::shared_ptr<State> state;

public:
    Cell() : state(std::make_shared<State>(T{})) {}
    explicit Cell(T initial) : state(std::make_shared<State>(std::move(initial))) {}

    /// The value, recording a dependency of the running effect.
    T const& Get() const {
        if (auto effect = Reactive::observer) {
            bool known = false;
            for (auto const& reader : state->readers)
                if (auto locked = reader.lock(); locked.get() == effect) { known = true; break; }
            if (!known) {
                state->readers.push_back(effect->weak_from_this());
                effect->sources.push_back(std::weak_ptr<Source>(std::static_pointer_cast<Source>(state)));
            }
        }
        return state->value;
    }

    /// Read without recording a dependency.
    T const& Peek() const { return state->value; }

    /// Change the value; readers re-run when it differs.
    void Set(T next) {
        if (state->value == next) return;
        state->value = std::move(next);
        Changed();
    }

    /// Re-run readers after changing the value in place.
    void Changed() const {
        std::vector<std::shared_ptr<Effect>> current;
        for (auto const& reader : state->readers)
            if (auto effect = reader.lock()) current.push_back(effect);
        state->readers.clear();
        for (auto const& effect : current) effect->Schedule();
    }

    T& Mutate() { return state->value; }
};

/// A counter cell for collections whose items cannot be compared.
class Version {
    Cell<int64_t> cell{0};
public:
    void Track() const { cell.Get(); }
    void Bump() { cell.Set(cell.Peek() + 1); }
};

// ---------------------------------------------------------------------------
// The application description generated with the catalog.

/// A failed command, shown to the user and reported to callers.
struct Failure {
    std::string code;
    std::string message;
};

using Done = std::function<void(std::optional<Failure> const&)>;

/// A catalog command: parameter types and result type.
struct CommandDef {
    std::string name;
    std::vector<BType> params;
    BType result;
    bool isQuery = false;
};

/// Typed drafts of a UI session, one instance per hosting window.
struct SessionDef {
    std::string name;
    std::vector<std::pair<std::string, BType>> fields;
};

/// `language -> key -> text`.
using Strings = std::unordered_map<std::string, std::unordered_map<std::string, QString>>;

/// Application metadata and schema definitions.
struct Catalog {
    std::string id;
    std::string bundleId;
    /// Text key of the application name.
    std::string name;
    std::string version;
    uint64_t fingerprint = 0;
    std::vector<std::string> languages;
    std::string defaultLanguage;
    Strings strings;
    /// Protocol, UI, media and session catalog types.
    TypeTable types;
    /// Engine state field types, by field index.
    std::vector<BType> state;
    /// Whether each engine state field uses incremental keyed-list patches.
    std::vector<bool> stateKeyed;
    /// Protocol commands and queries, by catalog index.
    std::vector<CommandDef> commands;
    std::vector<SessionDef> sessions;
    /// Result types of the framework session commands, by command index.
    std::vector<BType> sessionResults;
    std::string primary;
    std::vector<std::string> players;
    std::optional<double> compactBelow;
    std::optional<double> mediumBelow;
    std::optional<double> expandedBelow;
    std::optional<std::array<uint8_t, 3>> brandSeed;
    /// `[theme].dynamic_color`: follow the system accent/colors.
    bool dynamicColor = false;
    /// Extensions of each file kind `files:` names, such as `video`.
    std::vector<std::pair<std::string, std::vector<std::string>>> fileKinds;
    /// The kinds of `[[app.opens]]`: what no drop area takes goes to the engine.
    std::string opens;
    /// `text { ... }` of `style!`: a text style, its weight and its size in points.
    std::vector<std::tuple<std::string, std::string, std::optional<double>>> textStyles;
};

/// The freedesktop / Breeze icon theme name of a Bern icon name (SF Symbols
/// naming); empty when there is none. Generated with the catalog.
char const* IconThemeName(std::string_view name);
/// SVG path markup fallback when the system icon theme does not supply the symbol.
char const* IconPath(std::string_view name);

/// The generated application catalog (`app_catalog.cpp`).
Catalog BernCatalog();

// ---------------------------------------------------------------------------
// Localized text and the interface language.

namespace Text {
void Install(Catalog const& catalog);
/// The current language tag, recording a dependency.
std::string const& Language();
std::string const& PeekLanguage();
std::vector<std::string> const& Supported();
/// Switch the interface language. False for unsupported tags.
bool SetLanguage(std::string const& tag);
/// Whether the interface follows the system's language; records a dependency.
bool FollowsSystem();
/// Follow the system's language again, forgetting the one chosen.
void FollowSystem();
/// The translation of `key` in the current language.
QString Tr(std::string_view key);

/// A value a translated text shows: text, a number, or a calendar date.
struct Arg {
    enum class Kind : uint8_t { Text, Number, Date };
    Kind kind = Kind::Text;
    QString text;
    double number = 0;
    int64_t year = 0, month = 0, day = 0;

    Arg() = default;
    Arg(QString value) : text(std::move(value)) {}
    Arg(char const* value) : text(value ? QString::fromUtf8(value) : QString()) {}
    Arg(std::string_view value) : text(Wide(value)) {}
    Arg(std::string const& value) : text(Wide(value)) {}
};

/// An argument from a runtime value: numbers keep their value for plural branches.
Arg ArgOf(Value const& value);
/// A `CalendarDate` record (year, month, day) as a date argument.
Arg DateArg(Value const& value);
/// A translation in Bern's format filled from `args`.
QString Fmt(std::string_view key, std::initializer_list<std::pair<std::string_view, Arg>> args);
/// A language's own name for itself, such as "简体中文" or "English".
QString Autonym(std::string const& tag);
/// Text of a value for runtime data: numbers and texts, or enum labels with fields.
QString Display(Value const& value, char const* enumName);
/// The localized label of an enum variant.
QString Label(char const* enumName, uint32_t variant);
}

// ---------------------------------------------------------------------------
// The engine behind the in-process interface.

namespace Host {
inline Catalog const* catalog = nullptr;
inline BernApp* handle = nullptr;

/// What the front end handles: session commands from external entries.
inline std::function<void(uint64_t, Bytes)> onSessionRequest;
/// Called after engine state, a reply or media state arrived.
inline std::function<void()> onChange;

/// A reply token: the outcome goes to `done`, a failure also to `failed`.
uint64_t Token(Done done, std::function<void(Failure const&)> failed);

/// Run `work` on the Qt UI thread after the current call returns.
void Post(std::function<void()> work);
/// Milliseconds the UI thread spent on posted work so far.
inline double working = 0;
/// Run `work` on the Qt UI thread once `delay` has passed.
void After(std::chrono::milliseconds delay, std::function<void()> work);

/// Record command-line arguments from `main(argc, argv)` before `Claim`.
void SetCommandLine(int argc, char** argv);
/// Claim the single-instance Unix domain socket for `bundleId`. Returns false
/// when another instance owns it (after forwarding opened files and waking it).
bool Claim(std::string const& bundleId);
/// Ensure the QLocalServer listener is bound once QApplication is running.
void EnsureSingleInstanceServer();

inline std::function<void()> onActivate;
/// Whether the system started this process at logon, with `--at-login`.
inline bool atLogin = false;
/// Files the system opened with the application, as `file:` URLs.
inline std::vector<std::string> openedFiles;
inline std::function<void(std::vector<std::string> const&)> onOpen;

/// Whether the engine serves `url`, and the bytes it serves there.
bool Serves(std::string const& url);
std::vector<uint8_t> ServedBytes(std::string const& url);
/// The `file:` URL of a local path, and the local path of a `file:` URL.
std::string FileUrl(QString const& path);
std::optional<QString> FilePath(std::string const& url);

/// Start the engine for this front end. Returns an error message or nothing.
std::optional<std::string> Start(Catalog const& app, std::string const& resources);
void Stop();

/// Engine state field, recording a dependency.
Value const& EngineValue(int field);

/// Copy and release a buffer returned by the runtime.
Bytes Take(BernBuffer buffer);
/// `0, ...` or `1, code, message`.
std::optional<Failure> Status(Bytes const& bytes, Reader& reader);

/// Dispatch engine command `command` with its arguments.
void Dispatch(int command, Values const& args, Done done, std::function<void(Failure const&)> failed);

/// Query subscriptions by id, fed by the engine.
inline std::unordered_map<uint64_t, std::function<void(Bytes const&)>> queries;

inline std::string engineId;
}

// ---------------------------------------------------------------------------
// The media executor: custom media kernel (`FrameSink` / `NativeWindow`) when
// installed, or Qt Multimedia (`QMediaPlayer` + `QAudioOutput` + `QVideoSink`)
// when compiled with `BERN_WITH_MULTIMEDIA`.

/// The standard media commands declarations use on players.
enum class MediaOp : uint32_t { Open = 2, Play = 3, Pause = 4, Seek = 5, SetVolume = 6, SetMuted = 7 };

namespace Phase {
constexpr uint32_t Idle = 0, Loading = 1, Ready = 2, Playing = 3, Paused = 4, Buffering = 5, Ended = 6, Failed = 7, Unavailable = 8;
}

/// The merged state of one player, from the hub.
struct PlayerState {
    std::optional<std::string> source;
    uint32_t phase = Phase::Unavailable;
    int64_t positionMs = 0;
    std::optional<int64_t> durationMs;
    bool seekable = false;
    double volume = 1;
    bool muted = false;
    std::optional<std::string> error;

    bool operator==(PlayerState const&) const = default;
    bool Is(uint32_t p) const { return phase == p; }
    bool Playing() const { return Is(Phase::Playing) || Is(Phase::Buffering); }
    bool Playable() const { return source && !Is(Phase::Idle) && !Is(Phase::Failed) && !Is(Phase::Unavailable); }
    bool CanSeek() const { return Playable() && seekable && durationMs; }
    bool Controllable() const { return !Is(Phase::Unavailable); }
    bool ShowsFrames() const { return Is(Phase::Ready) || Is(Phase::Playing) || Is(Phase::Paused) || Is(Phase::Buffering) || Is(Phase::Ended); }
    std::string Describe() const;
};

namespace Media {
/// Attach the application's media kernel if present, otherwise attach the
/// Qt Multimedia executor.
void AttachExecutor();
void DetachExecutor();
/// True when the application's custom media kernel executes every player.
bool Kernel();
/// `SurfaceKind` code accepted by the kernel (`2` = FrameSink, `3` = NativeWindow).
uint32_t KernelSurfaceKind();

/// A kernel surface's size on screen: physical pixels (>= 1) and scale factor.
struct SurfaceSize {
    uint32_t width = 1, height = 1;
    double scale = 1;
    bool operator==(SurfaceSize const&) const = default;
};

/// Attach a registered `FrameSink` handle to the kernel for `player`, starting
/// the display frame clock. Returns the view token.
std::string AttachFrameSink(uint64_t sinkHandle, SurfaceSize size, uint32_t fit, std::string const& player, std::string const& window);
/// Attach a native window handle (X11/Wayland) to the kernel for `player`.
std::string AttachNativeWindow(uint64_t windowHandle, SurfaceSize size, uint32_t fit, std::string const& player, std::string const& window);
void Resize(std::string const& token, SurfaceSize size);
void Detach(std::string const& token);

void ReceiveState(Bytes const& bytes);
void Request(Bytes const& bytes);

/// A decoded video frame pushed by the Qt Multimedia executor to registered views.
struct Frames {
    QImage frame;
    uint32_t width = 0;
    uint32_t height = 0;
    uint64_t serial = 0;
};

/// Register a video view callback for `player`; `changed` runs on the Qt UI
/// thread whenever a new frame or video dimensions arrive. Returns screen token.
uint64_t Show(std::string const& player, std::function<void(Frames const&)> changed);
void Hide(uint64_t screen);
void Resize(uint64_t screen, uint32_t width, uint32_t height);

/// Dispatch a standard media command on `player`.
void Send(MediaOp op, std::string const& player, Values const& args, std::function<void(Failure const&)> failed);
std::optional<Failure> Create(std::string const& player, std::string const& owner);
std::optional<Failure> Bind(std::string const& player, std::optional<std::string> const& url);
void Release(std::string const& player);
std::string AttachView(std::string const& player, std::string const& window);
void DetachView(std::string const& token);

/// The hub's state of `player`, recording a dependency.
std::optional<PlayerState> State(std::string const& player);
std::optional<PlayerState> Peek(std::string const& player);
std::string Time(int64_t milliseconds);
}

// ---------------------------------------------------------------------------
// Development snapshots and appearance override.

namespace Dev {
/// `BERN_SNAPSHOT_DIR`, when set.
std::optional<QString> SnapshotDirectory();
/// `BERN_APPEARANCE`: "light", "dark" or empty.
std::string Appearance();
/// Encode `image` as a PNG at `path` on a background thread.
void SavePng(QImage const& image, QString const& path);
}

/// Resolve a font family name against process-registered local fonts.
QString ResolveFontSource(QString const& name);

/// Monotonic high-resolution clock in milliseconds.
inline double MonotonicMillis() {
    auto now = std::chrono::steady_clock::now().time_since_epoch();
    return std::chrono::duration<double, std::milli>(now).count();
}

/// Framework performance trace helpers backed by `bern_trace_*`.
namespace Trace {
inline constexpr uint32_t kCategoryUI = 1u << 1;
inline constexpr uint32_t kKindUiSpan = 8u;

inline bool Enabled(uint32_t categories = kCategoryUI) {
    return (bern_trace_mask() & categories) != 0;
}

inline uint64_t Now() { return bern_trace_now(); }

inline void UiSpan(std::string_view name, uint64_t t0, uint64_t t1, uint64_t key = 0, uint32_t category = kCategoryUI) {
    if ((bern_trace_mask() & category) == 0) return;
    bern_trace_ui(kKindUiSpan, key, category, 0, t0, t1, reinterpret_cast<uint8_t const*>(name.data()), name.size());
}
}

}  // namespace bern
