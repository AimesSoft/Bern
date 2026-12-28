// Bern runtime for Windows: the shared part, compiled once.
// Generated build input; do not edit.

// Through the precompiled header, which starts with bern_base.h.
#include "bern_pch.h"

#include <audiosessiontypes.h>
#include <d3d11_4.h>
#include <dwrite_3.h>
#include <mfapi.h>
#include <mferror.h>
#include <mfmediaengine.h>
#if BERN_WITH_WINUI && BERN_PARALLEL_ENGINE
#include <roapi.h>
#endif
#include <shellapi.h>
#include <shlobj.h>
#include <shlwapi.h>

#include <climits>
#include <condition_variable>
#include <cwctype>
#include <thread>

#include <winrt/Windows.Globalization.h>
#include <winrt/Windows.Graphics.Imaging.h>
#include <winrt/Windows.Storage.h>
#include <winrt/Windows.Storage.Streams.h>
#include <winrt/Windows.System.UserProfile.h>

// In ntdll and the driver kit's headers only. `GetVersionEx` is deprecated.
extern "C" LONG WINAPI RtlGetVersion(OSVERSIONINFOW* version);

namespace bern {

bool OnWindows11() {
    static bool const newer = [] {
        OSVERSIONINFOW version{sizeof(version)};
        return RtlGetVersion(&version) == 0 && version.dwBuildNumber >= 22000;
    }();
    return newer;
}

#ifndef CREATE_WAITABLE_TIMER_HIGH_RESOLUTION
#define CREATE_WAITABLE_TIMER_HIGH_RESOLUTION 0x00000002
#endif

namespace CompositorClock {

using BoostFn = HRESULT(WINAPI*)(BOOL);
using WaitFn = HRESULT(WINAPI*)(UINT, HANDLE const*, DWORD);

struct Api {
    HMODULE module = LoadLibraryExW(L"dcomp.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);
    BoostFn boost = module ? reinterpret_cast<BoostFn>(GetProcAddress(module, "DCompositionBoostCompositorClock")) : nullptr;
    WaitFn wait = module ? reinterpret_cast<WaitFn>(GetProcAddress(module, "DCompositionWaitForCompositorClock")) : nullptr;
};

static Api const& Load() {
    static Api const api;
    return api;
}

static std::mutex boostLock;
static int boostCount = 0;

void Acquire() {
    auto const& api = Load();
    if (!api.boost) return;
    std::lock_guard guard(boostLock);
    if (++boostCount == 1) api.boost(TRUE);
}

void Release() {
    auto const& api = Load();
    if (!api.boost) return;
    std::lock_guard guard(boostLock);
    if (boostCount > 0 && --boostCount == 0) api.boost(FALSE);
}

bool Wait(DWORD timeoutMs) {
    auto const& api = Load();
    return api.wait && SUCCEEDED(api.wait(0, nullptr, timeoutMs));
}

static std::atomic<uint64_t> refreshGeneration{1};
static std::mutex refreshCacheLock;
static uint64_t cachedRefreshGen = 0;
static HMONITOR cachedRefreshMonitor = nullptr;
static std::chrono::steady_clock::time_point cachedRefreshAt{};
static double cachedRefreshPeriod = 1.0 / 60.0;

void InvalidateRefreshPeriod() {
    refreshGeneration.fetch_add(1, std::memory_order_release);
}

double RefreshPeriod(HWND hwnd) {
    HMONITOR queryMonitor = hwnd ? MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) : nullptr;
    auto now = std::chrono::steady_clock::now();
    uint64_t gen = refreshGeneration.load(std::memory_order_acquire);
    {
        std::lock_guard guard(refreshCacheLock);
        if (cachedRefreshGen == gen && cachedRefreshMonitor == queryMonitor && (now - cachedRefreshAt) < std::chrono::seconds(5))
            return cachedRefreshPeriod;
    }

    double period = 1.0 / 60.0;
    HMONITOR monitor = queryMonitor ? queryMonitor : MonitorFromPoint(POINT{0, 0}, MONITOR_DEFAULTTOPRIMARY);
    MONITORINFOEXW info{};
    info.cbSize = sizeof(info);
    bool resolved = false;
    if (monitor && GetMonitorInfoW(monitor, &info)) {
        DEVMODEW mode{};
        mode.dmSize = sizeof(mode);
        if (EnumDisplaySettingsW(info.szDevice, ENUM_CURRENT_SETTINGS, &mode) && mode.dmDisplayFrequency > 1) {
            period = 1.0 / static_cast<double>(mode.dmDisplayFrequency);
            resolved = true;
        }
    }
    if (!resolved) {
        DWM_TIMING_INFO timing{};
        timing.cbSize = sizeof(timing);
        if (SUCCEEDED(DwmGetCompositionTimingInfo(nullptr, &timing)) && timing.qpcRefreshPeriod > 0) {
            LARGE_INTEGER frequency{};
            QueryPerformanceFrequency(&frequency);
            if (frequency.QuadPart > 0) {
                double seconds = static_cast<double>(timing.qpcRefreshPeriod) / static_cast<double>(frequency.QuadPart);
                if (seconds >= 0.0005 && seconds <= 0.1) period = seconds;
            }
        }
    }
    {
        std::lock_guard guard(refreshCacheLock);
        cachedRefreshGen = gen;
        cachedRefreshMonitor = queryMonitor;
        cachedRefreshAt = now;
        cachedRefreshPeriod = period;
    }
    return period;
}

}

void Report(std::string_view message) {
    std::fprintf(stderr, "bern: %.*s\n", static_cast<int>(message.size()), message.data());
    std::fflush(stderr);
    constexpr std::string_view kTarget = "bern.winui3";
    bern_log(
        3,
        reinterpret_cast<uint8_t const*>(kTarget.data()),
        kTarget.size(),
        reinterpret_cast<uint8_t const*>(message.data()),
        message.size());
}

void ReportCurrent(char const* where) {
    try {
        throw;
    } catch (winrt::hresult_error const& error) {
        Report(std::string(where) + ": " + Utf8(error.message()));
    } catch (std::exception const& error) {
        Report(std::string(where) + ": " + error.what());
    } catch (...) {
        Report(std::string(where) + ": unknown error");
    }
}

// ---------------------------------------------------------------------------
// Values

static Values const kNoValues;
static std::string const kNoText;

Values const& Value::Items() const { return (box && kind != Kind::Text) ? *static_cast<Values const*>(box.get()) : kNoValues; }
std::string const& Value::Str() const { return (box && kind == Kind::Text) ? *static_cast<std::string const*>(box.get()) : kNoText; }

bool Value::operator==(Value const& other) const {
    if (kind != other.kind) return false;
    switch (kind) {
    case Kind::Unit: return true;
    case Kind::Bool: return b == other.b;
    case Kind::Int: return i == other.i;
    case Kind::Float: return f == other.f;
    case Kind::Text: return box == other.box || Str() == other.Str();
    case Kind::Enum:
        if (variant != other.variant) return false;
        [[fallthrough]];
    default:
        return box == other.box || Items() == other.Items();
    }
}

namespace Codec {

void Encode(Value const& value, BType const& type, TypeTable const& types, Writer& w) {
    switch (type.kind) {
    case BType::Kind::Unit: return;
    case BType::Kind::Bool: w.U8(value.b ? 1 : 0); return;
    case BType::Kind::Int: w.I64(value.kind == Value::Kind::Float ? static_cast<int64_t>(value.f) : value.i); return;
    case BType::Kind::Float: w.F64(value.kind == Value::Kind::Int ? static_cast<double>(value.i) : value.f); return;
    case BType::Kind::Text: w.Text(value.Str()); return;
    case BType::Kind::Enum: {
        w.U32(value.variant);
        auto found = types.enums.find(type.name);
        if (found == types.enums.end() || value.variant >= found->second.size()) return;
        auto const& fields = found->second[value.variant].fields;
        auto const& items = value.Items();
        for (size_t i = 0; i < fields.size() && i < items.size(); ++i) Encode(items[i], fields[i], types, w);
        return;
    }
    case BType::Kind::Optional:
        if (!value.IsSome()) { w.U8(0); return; }
        w.U8(1);
        Encode(value.Items()[0], *type.inner, types, w);
        return;
    case BType::Kind::Record: {
        auto found = types.records.find(type.name);
        if (found == types.records.end()) return;
        auto const& items = value.Items();
        for (size_t i = 0; i < found->second.size() && i < items.size(); ++i) Encode(items[i], found->second[i], types, w);
        return;
    }
    case BType::Kind::List: {
        auto const& items = value.Items();
        w.U32(static_cast<uint32_t>(items.size()));
        for (auto const& item : items) Encode(item, *type.inner, types, w);
        return;
    }
    }
}

Value Decode(BType const& type, TypeTable const& types, Reader& r) {
    switch (type.kind) {
    case BType::Kind::Unit: return Value::Unit();
    case BType::Kind::Bool: {
        auto byte = r.U8();
        if (byte > 1) throw DecodeError("invalid bool byte");
        return Value::Bool(byte == 1);
    }
    case BType::Kind::Int: return Value::Int(r.I64());
    case BType::Kind::Float: return Value::Float(r.F64());
    case BType::Kind::Text: return Value::Text(r.Text());
    case BType::Kind::Enum: {
        auto found = types.enums.find(type.name);
        if (found == types.enums.end()) throw DecodeError("unknown enum `" + type.name + "`");
        auto index = r.U32();
        if (index >= found->second.size()) throw DecodeError("`" + type.name + "` has no such variant");
        Values fields;
        for (auto const& field : found->second[index].fields) fields.push_back(Decode(field, types, r));
        return Value::Enum(index, std::move(fields));
    }
    case BType::Kind::Optional: {
        auto flag = r.U8();
        if (flag == 0) return Value::None();
        if (flag != 1) throw DecodeError("invalid optional flag");
        return Value::Some(Decode(*type.inner, types, r));
    }
    case BType::Kind::Record: {
        auto found = types.records.find(type.name);
        if (found == types.records.end()) throw DecodeError("unknown record `" + type.name + "`");
        Values fields;
        for (auto const& field : found->second) fields.push_back(Decode(field, types, r));
        return Value::Record(std::move(fields));
    }
    case BType::Kind::List: {
        auto count = r.U32();
        Values items;
        items.reserve(count);
        for (uint32_t i = 0; i < count; ++i) items.push_back(Decode(*type.inner, types, r));
        return Value::List(std::move(items));
    }
    }
    throw DecodeError("unknown type");
}

Value DecodeStateField(BType const& type, bool keyed, Value const& current, TypeTable const& types, Reader& r) {
    if (!keyed) return Decode(type, types, r);
    auto mode = r.U8();
    if (mode == 0) return Decode(type, types, r);
    if (mode != 1 || type.kind != BType::Kind::List || current.kind != Value::Kind::List)
        throw DecodeError("invalid keyed list patch");
    auto total = r.U32();
    auto segments = r.U32();
    auto const& prev = current.Items();
    Values out;
    out.reserve(std::min<uint32_t>(total, 4096));
    for (uint32_t s = 0; s < segments; ++s) {
        auto tag = r.U8();
        if (tag == 0) {
            auto start = static_cast<size_t>(r.U32());
            auto len = static_cast<size_t>(r.U32());
            if (start > prev.size() || len > prev.size() - start)
                throw DecodeError("keyed list copy out of bounds");
            out.insert(out.end(), prev.begin() + start, prev.begin() + start + len);
        } else if (tag == 1) {
            auto len = r.U32();
            for (uint32_t i = 0; i < len; ++i) out.push_back(Decode(*type.inner, types, r));
        } else {
            throw DecodeError("invalid keyed list segment");
        }
    }
    if (out.size() != total) throw DecodeError("keyed list length mismatch");
    return Value::List(std::move(out));
}

Bytes ToBytes(Value const& value, BType const& type, TypeTable const& types) {
    Writer w;
    Encode(value, type, types, w);
    return std::move(w.bytes);
}

}

namespace R {

Value At(Value const& value, std::initializer_list<int> path) {
    Value current = value;
    for (int index : path) {
        if (current.kind != Value::Kind::Record || index >= static_cast<int>(current.Items().size())) return Value::Unit();
        Value next = current.Items()[index];
        current = std::move(next);
    }
    return current;
}

Value Neg(Value const& value) {
    if (value.kind == Value::Kind::Int) return Value::Int(-value.i);
    if (value.kind == Value::Kind::Float) return Value::Float(-value.f);
    return value;
}

static std::optional<int> Order(Value const& a, Value const& b) {
    auto compare = [](auto x, auto y) { return x < y ? -1 : x > y ? 1 : 0; };
    using K = Value::Kind;
    if (a.kind == K::Int && b.kind == K::Int) return compare(a.i, b.i);
    if (a.kind == K::Float && b.kind == K::Float) return compare(a.f, b.f);
    if (a.kind == K::Int && b.kind == K::Float) return compare(static_cast<double>(a.i), b.f);
    if (a.kind == K::Float && b.kind == K::Int) return compare(a.f, static_cast<double>(b.i));
    if (a.kind == K::Text && b.kind == K::Text) return a.Str().compare(b.Str()) < 0 ? -1 : a.Str() == b.Str() ? 0 : 1;
    return std::nullopt;
}

Value Lt(Value const& a, Value const& b) { auto o = Order(a, b); return Value::Bool(o && *o < 0); }
Value Le(Value const& a, Value const& b) { auto o = Order(a, b); return Value::Bool(o && *o <= 0); }
Value Gt(Value const& a, Value const& b) { auto o = Order(a, b); return Value::Bool(o && *o > 0); }
Value Ge(Value const& a, Value const& b) { auto o = Order(a, b); return Value::Bool(o && *o >= 0); }

std::optional<Value> Some(Value const& value) {
    if (value.IsSome()) return value.Items()[0];
    return std::nullopt;
}

std::string Number(double value) {
    if (value == std::floor(value) && std::abs(value) < 1e15) return std::to_string(static_cast<int64_t>(value));
    char buffer[64];
    auto result = std::to_chars(buffer, buffer + sizeof buffer, value);
    return std::string(buffer, result.ptr);
}

winrt::hstring Plain(Value const& value) {
    switch (value.kind) {
    case Value::Kind::Text: return Wide(value.Str());
    case Value::Kind::Int: return winrt::to_hstring(value.i);
    case Value::Kind::Float: return Wide(Number(value.f));
    case Value::Kind::Bool: return value.b ? L"true" : L"false";
    default: return L"";
    }
}

double AsDouble(Value const& value) {
    if (value.kind == Value::Kind::Float) return value.f;
    if (value.kind == Value::Kind::Int) return static_cast<double>(value.i);
    return 0;
}

std::vector<double> Numbers(Value const& value) {
    std::vector<double> numbers;
    if (value.kind != Value::Kind::List) return numbers;
    for (auto const& item : value.Items()) numbers.push_back(AsDouble(item));
    return numbers;
}

std::optional<std::string> Url(Value const& value) {
    Value inner = value;
    if (inner.kind == Value::Kind::Optional) {
        if (!inner.IsSome()) return std::nullopt;
        Value some = inner.Items()[0];
        inner = std::move(some);
    }
    if (inner.kind == Value::Kind::Record && !inner.Items().empty() && inner.Items()[0].kind == Value::Kind::Text && !inner.Items()[0].Str().empty())
        return inner.Items()[0].Str();
    return std::nullopt;
}

std::string VariantName(Value const& value, char const* enumName) {
    if (value.kind != Value::Kind::Enum || !Host::catalog) return {};
    auto found = Host::catalog->types.enums.find(enumName);
    if (found == Host::catalog->types.enums.end() || value.variant >= found->second.size()) return {};
    return found->second[value.variant].name;
}

std::string AsText(Value const& value) { return value.kind == Value::Kind::Text ? value.Str() : std::string(); }
Values const& AsList(Value const& value) { return value.kind == Value::Kind::List ? value.Items() : kNoValues; }

std::optional<uint32_t> Tag(Value const& value) {
    if (value.kind == Value::Kind::Enum) return value.variant;
    return std::nullopt;
}

Value Payload(Value const& value, int field) {
    if (value.kind == Value::Kind::Enum && field < static_cast<int>(value.Items().size())) return value.Items()[field];
    return Value::Unit();
}

std::string KeyText(Value const& value) {
    switch (value.kind) {
    case Value::Kind::Int: return std::to_string(value.i);
    case Value::Kind::Text: return value.Str();
    case Value::Kind::Float: return Number(value.f);
    case Value::Kind::Bool: return value.b ? "true" : "false";
    case Value::Kind::Enum: return std::to_string(value.variant);
    default: return {};
    }
}

}

// ---------------------------------------------------------------------------
// Reactive

void Scope::OnDispose(std::function<void()> cleanup) {
    if (disposed || silenced) cleanup();
    else cleanups.push_back(std::move(cleanup));
}

void Scope::OnImmediateDispose(std::function<void()> cleanup) {
    if (disposed || silenced) cleanup();
    else immediateCleanups.push_back(std::move(cleanup));
}

std::shared_ptr<bool> Scope::LiveToken() {
    if (!live) live = std::make_shared<bool>(!silenced && !disposed);
    return live;
}

void Scope::Silence() {
    if (silenced) return;
    silenced = true;
    if (live) *live = false;
    auto immediate = std::move(immediateCleanups);
    immediateCleanups.clear();
    for (auto it = immediate.rbegin(); it != immediate.rend(); ++it) {
        try { (*it)(); } catch (...) { ReportCurrent("cleanup"); }
    }
    auto pendingEffects = std::move(effects);
    effects.clear();
    for (auto const& weak : pendingEffects) {
        if (auto effect = weak.lock()) effect->Silence();
    }
}

bool Scope::DisposeSome(size_t batch) {
    if (disposed) return true;
    Silence();
    size_t ran = 0;
    while (!cleanups.empty() && ran < batch) {
        auto fn = std::move(cleanups.back());
        cleanups.pop_back();
        try { fn(); } catch (...) { ReportCurrent("cleanup"); }
        ++ran;
    }
    if (cleanups.empty()) {
        disposed = true;
        return true;
    }
    return false;
}

void Scope::Dispose() {
    if (disposed) return;
    Silence();
    disposed = true;
    auto pending = std::move(cleanups);
    cleanups.clear();
    for (auto it = pending.rbegin(); it != pending.rend(); ++it) {
        try { (*it)(); } catch (...) { ReportCurrent("cleanup"); }
    }
}

void Effect::Schedule() {
    if (disposed || silenced) return;
    if (Reactive::depth > 0) {
        if (!queued) {
            queued = true;
            Reactive::queue.push_back(shared_from_this());
        }
    } else {
        Run();
    }
}

static void ClearSources(Effect* effect) {
    auto sources = std::move(effect->sources);
    effect->sources.clear();
    for (auto const& source : sources)
        if (auto locked = source.lock()) locked->Forget(effect);
}

void Effect::Run() {
    queued = false;
    if (disposed || silenced) return;
    // The run may end this effect; it stays alive until the run returns.
    auto self = shared_from_this();
    ClearSources(this);
    // Scopes created by the previous run end before the next one.
    auto previous = std::move(inner);
    if (previous) previous->Dispose();
    inner = std::make_unique<Scope>();
    auto scope = inner.get();
    auto saved = Reactive::observer;
    Reactive::observer = this;
    try {
        scope->Run(body);
    } catch (...) {
        ReportCurrent("effect");
    }
    Reactive::observer = saved;
    // Keep the previous scope until here: a cleanup may still be running.
    previous.reset();
}

void Effect::Silence() {
    if (silenced || disposed) return;
    silenced = true;
    if (inner) inner->Silence();
}

void Effect::Dispose() {
    if (disposed) return;
    silenced = true;
    disposed = true;
    ClearSources(this);
    if (inner) inner->Dispose();
}

namespace Reactive {

static std::vector<std::shared_ptr<Effect>> unowned;

void Run(std::function<void()> body) {
    auto effect = std::make_shared<Effect>();
    effect->body = std::move(body);
    if (current) {
        current->effects.push_back(effect);
        current->OnDispose([effect] { effect->Dispose(); });
    } else {
        unowned.push_back(effect);
    }
    effect->Run();
}

void OnCleanup(std::function<void()> cleanup) {
    if (current) current->OnDispose(std::move(cleanup));
}

void OnImmediateCleanup(std::function<void()> cleanup) {
    if (current) current->OnImmediateDispose(std::move(cleanup));
}

void Drain() {
    if (drainDepth == 0) ++drainEpoch;
    ++drainDepth;
    struct Guard {
        ~Guard() { --drainDepth; }
    } guard;
    while (!queue.empty()) {
        auto next = std::move(queue);
        queue.clear();
        for (auto const& effect : next) effect->Run();
    }
}

}

// ---------------------------------------------------------------------------
// Text

namespace Text {

using Table = std::unordered_map<std::string, winrt::hstring>;

static Strings const* all = nullptr;
static std::vector<std::string> supported;
static Cell<std::string> language{std::string("en")};
/// The catalog's own language, for a system language it has no texts for.
static std::string defaultLanguage;
/// No language is chosen in the app: the system's is shown.
static Cell<bool> followsSystem{true};
static Cell<Table const*> strings{nullptr};

static Table const* TableFor(std::string const& tag) {
    if (!all) return nullptr;
    auto found = all->find(tag);
    return found == all->end() ? nullptr : &found->second;
}

static std::string Lower(std::string text) {
    std::transform(text.begin(), text.end(), text.begin(), [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
    return text;
}

/// The supported language that best matches the user's languages.
static std::string Choose(std::string const& fallback) {
    std::vector<std::string> wanted;
    try {
        for (auto const& tag : winrt::Windows::System::UserProfile::GlobalizationPreferences::Languages())
            wanted.push_back(Utf8(tag));
    } catch (...) {
    }
    wchar_t locale[LOCALE_NAME_MAX_LENGTH];
    if (GetUserDefaultLocaleName(locale, LOCALE_NAME_MAX_LENGTH) > 0) wanted.push_back(winrt::to_string(locale));
    for (auto const& tag : wanted)
        for (auto const& candidate : supported)
            if (Lower(candidate) == Lower(tag)) return candidate;
    for (auto const& tag : wanted) {
        auto lower = Lower(tag);
        auto starts = [&](char const* prefix) { return lower.rfind(prefix, 0) == 0; };
        // zh-CN, zh-SG → zh-Hans; zh-TW, zh-HK → zh-Hant.
        std::string script = starts("zh-tw") || starts("zh-hk") || starts("zh-mo") || starts("zh-hant") ? "zh-hant"
            : starts("zh") ? "zh-hans"
            : lower.substr(0, lower.find('-'));
        for (auto const& candidate : supported)
            if (Lower(candidate) == script) return candidate;
        for (auto const& candidate : supported)
            if (Lower(candidate).substr(0, Lower(candidate).find('-')) == script) return candidate;
    }
    return fallback;
}

/// Where the language chosen in the app is kept, a value per program: it
/// stays through a restart.
static constexpr wchar_t kKeptLanguages[] = L"Software\\Bern\\Language";

static std::wstring ProgramName() {
    wchar_t path[MAX_PATH] = {};
    GetModuleFileNameW(nullptr, path, MAX_PATH);
    std::wstring name(path);
    return name.substr(name.find_last_of(L'\\') + 1);
}

static std::string KeptLanguage() {
    wchar_t value[64] = {};
    DWORD size = sizeof value;
    if (RegGetValueW(HKEY_CURRENT_USER, kKeptLanguages, ProgramName().c_str(), RRF_RT_REG_SZ, nullptr, value, &size) != ERROR_SUCCESS)
        return {};
    return winrt::to_string(value);
}

static void KeepLanguage(std::string const& tag) {
    auto value = winrt::to_hstring(tag);
    RegSetKeyValueW(HKEY_CURRENT_USER, kKeptLanguages, ProgramName().c_str(), REG_SZ, value.c_str(),
                    static_cast<DWORD>((value.size() + 1) * sizeof(wchar_t)));
}

static void ForgetLanguage() {
    HKEY key = nullptr;
    if (RegOpenKeyExW(HKEY_CURRENT_USER, kKeptLanguages, 0, KEY_SET_VALUE, &key) != ERROR_SUCCESS) return;
    RegDeleteValueW(key, ProgramName().c_str());
    RegCloseKey(key);
}

void Install(Catalog const& catalog) {
    all = &catalog.strings;
    supported = catalog.languages;
    defaultLanguage = catalog.defaultLanguage;
    auto kept = KeptLanguage();
    bool known = std::find(supported.begin(), supported.end(), kept) != supported.end();
    auto chosen = known ? kept : Choose(catalog.defaultLanguage);
    followsSystem.Set(!known);
    language.Set(chosen);
    bern_platform_language(reinterpret_cast<uint8_t const*>(chosen.data()), chosen.size());
    strings.Set(TableFor(chosen));
}

std::string const& Language() { return language.Get(); }
std::string const& PeekLanguage() { return language.Peek(); }
std::vector<std::string> const& Supported() { return supported; }

bool SetLanguage(std::string const& tag) {
    if (std::find(supported.begin(), supported.end(), tag) == supported.end()) return false;
    KeepLanguage(tag);
    Reactive::Batch([&] {
        followsSystem.Set(false);
        language.Set(tag);
        strings.Set(TableFor(tag));
    });
    bern_platform_language(reinterpret_cast<uint8_t const*>(tag.data()), tag.size());
    return true;
}

bool FollowsSystem() { return followsSystem.Get(); }

void FollowSystem() {
    ForgetLanguage();
    auto chosen = Choose(defaultLanguage);
    Reactive::Batch([&] {
        followsSystem.Set(true);
        language.Set(chosen);
        strings.Set(TableFor(chosen));
    });
    bern_platform_language(reinterpret_cast<uint8_t const*>(chosen.data()), chosen.size());
}

winrt::hstring Tr(std::string_view key) {
    if (auto table = strings.Get()) {
        auto found = table->find(std::string(key));
        if (found != table->end()) return found->second;
    }
    return Wide(key);
}

using Args = std::vector<std::pair<std::string, Arg>>;

/// One part of a parsed text.
struct Piece {
    enum class Kind : uint8_t { Text, Value, Hash, Plural, Date, Duration };
    Kind kind = Kind::Text;
    /// The text, or the name of the argument.
    std::wstring text;
    std::wstring pattern;
    std::vector<std::pair<std::wstring, std::vector<Piece>>> branches;
};

/// Parses a translated text. The compiler checked the format, so the
/// parser trusts its shape.
struct Parser {
    std::wstring_view chars;
    size_t at = 0;

    static std::wstring Trim(std::wstring_view text) {
        auto start = text.find_first_not_of(L" \t\r\n");
        if (start == std::wstring_view::npos) return {};
        auto end = text.find_last_not_of(L" \t\r\n");
        return std::wstring(text.substr(start, end - start + 1));
    }

    std::wstring Word(std::wstring_view stops) {
        auto start = at;
        while (at < chars.size() && stops.find(chars[at]) == std::wstring_view::npos) ++at;
        return Trim(chars.substr(start, at - start));
    }

    /// Pieces up to the end, or up to the `}` that closes a plural branch.
    std::vector<Piece> Message(bool branch) {
        std::vector<Piece> pieces;
        auto push = [&](wchar_t c) {
            if (!pieces.empty() && pieces.back().kind == Piece::Kind::Text) pieces.back().text.push_back(c);
            else pieces.push_back({Piece::Kind::Text, std::wstring(1, c)});
        };
        while (at < chars.size()) {
            auto c = chars[at];
            wchar_t next = at + 1 < chars.size() ? chars[at + 1] : 0;
            if (c == L'{' && next == L'{') { push(L'{'); at += 2; }
            else if (c == L'}' && branch) return pieces;
            else if (c == L'}' && next == L'}') { push(L'}'); at += 2; }
            else if (c == L'#' && branch) { pieces.push_back({Piece::Kind::Hash}); ++at; }
            else if (c == L'{') { ++at; pieces.push_back(Placeholder()); }
            else { push(c); ++at; }
        }
        return pieces;
    }

    Piece Placeholder() {
        auto name = Word(L",{}");
        if (at >= chars.size() || chars[at] != L',') {
            ++at;
            return {Piece::Kind::Value, name};
        }
        ++at;
        auto kind = Word(L",{}");
        ++at;
        if (kind != L"plural") {
            auto pattern = Word(L"{}");
            ++at;
            return {kind == L"date" ? Piece::Kind::Date : Piece::Kind::Duration, name, pattern};
        }
        Piece plural{Piece::Kind::Plural, name};
        while (true) {
            while (at < chars.size() && std::iswspace(chars[at])) ++at;
            if (at >= chars.size() || chars[at] == L'}') {
                ++at;
                return plural;
            }
            auto selector = Word(L"{}");
            ++at;
            auto branch = Message(true);
            plural.branches.emplace_back(std::move(selector), std::move(branch));
            ++at;
        }
    }
};

static Arg const* Find(Args const& args, std::wstring const& name) {
    auto key = winrt::to_string(name);
    for (auto const& [argName, value] : args)
        if (argName == key) return &value;
    return nullptr;
}

static std::wstring Pad2(int64_t value) {
    auto text = std::to_wstring(value);
    return value >= 0 && value < 10 ? L"0" + text : text;
}

static int64_t FloorDiv(int64_t a, int64_t b) {
    auto quotient = a / b;
    return a % b != 0 && (a < 0) != (b < 0) ? quotient - 1 : quotient;
}

/// The day of the week, 0 for Monday.
static int64_t Weekday(int64_t year, int64_t month, int64_t day) {
    static constexpr int64_t offsets[] = {0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4};
    auto m = std::clamp<int64_t>(month, 1, 12);
    auto y = m < 3 ? year - 1 : year;
    auto sundayFirst = ((y + FloorDiv(y, 4) - FloorDiv(y, 100) + FloorDiv(y, 400) + offsets[m - 1] + day) % 7 + 7) % 7;
    return (sundayFirst + 6) % 7;
}

/// Runs of one pattern letter, and the characters between them.
static std::vector<std::pair<wchar_t, int>> Runs(std::wstring_view pattern) {
    std::vector<std::pair<wchar_t, int>> out;
    for (auto c : pattern) {
        bool letter = (c >= L'a' && c <= L'z') || (c >= L'A' && c <= L'Z');
        if (!out.empty() && out.back().first == c && letter) ++out.back().second;
        else out.emplace_back(c, 1);
    }
    return out;
}

static std::wstring Name(std::string const& key) { return std::wstring(Tr(key)); }

static std::wstring FormatDate(std::wstring_view pattern, int64_t year, int64_t month, int64_t day) {
    std::wstring out;
    for (auto [c, count] : Runs(pattern)) {
        if (c == L'y') out += count == 2 ? Pad2((year % 100 + 100) % 100) : std::to_wstring(year);
        else if (c == L'M' && count == 1) out += std::to_wstring(month);
        else if (c == L'M' && count == 2) out += Pad2(month);
        else if (c == L'M' && count == 3) out += Name("bern.date.month." + std::to_string(month));
        else if (c == L'M') out += Name("bern.date.month_long." + std::to_string(month));
        else if (c == L'd') out += count == 1 ? std::to_wstring(day) : Pad2(day);
        else if (c == L'E' && count == 3) out += Name("bern.date.weekday." + std::to_string(Weekday(year, month, day) + 1));
        else if (c == L'E') out += Name("bern.date.weekday_long." + std::to_string(Weekday(year, month, day) + 1));
        else out.append(count, c);
    }
    return out;
}

/// Seconds as `h`, `m` and `s` fields; the largest field written takes
/// what the larger ones would hold.
static std::wstring FormatDuration(std::wstring_view pattern, double seconds) {
    int64_t total = std::isfinite(seconds) ? static_cast<int64_t>(std::floor(std::max(0.0, seconds))) : 0;
    bool hours = pattern.find(L'h') != std::wstring_view::npos;
    bool minutes = pattern.find(L'm') != std::wstring_view::npos;
    std::wstring out;
    for (auto [c, count] : Runs(pattern)) {
        std::optional<int64_t> value;
        if (c == L'h') value = total / 3600;
        else if (c == L'm') value = hours ? total % 3600 / 60 : total / 60;
        else if (c == L's') value = hours || minutes ? total % 60 : total;
        if (value) out += count == 2 ? Pad2(*value) : std::to_wstring(*value);
        else out.append(count, c);
    }
    return out;
}

static std::pair<double, std::wstring> NumberOf(Arg const* arg) {
    if (!arg) return {0, L""};
    if (arg->kind == Arg::Kind::Number) return {arg->number, std::wstring(arg->text)};
    if (arg->kind == Arg::Kind::Text) {
        auto text = winrt::to_string(arg->text);
        double value = 0;
        auto result = std::from_chars(text.data(), text.data() + text.size(), value);
        if (result.ec != std::errc() || result.ptr != text.data() + text.size()) value = 0;
        return {value, std::wstring(arg->text)};
    }
    return {0, L""};
}

static char const* PluralCategory(std::string const& language, double number) {
    auto base = language.substr(0, language.find_first_of("-_"));
    static constexpr char const* oneForm[] = {"zh", "ja", "ko", "vi", "th", "id", "ms"};
    bool single = std::any_of(std::begin(oneForm), std::end(oneForm), [&](char const* tag) { return base == tag; });
    return !single && number == 1 ? "one" : "other";
}

static void Write(std::wstring& out, std::vector<Piece> const& pieces, std::string const& language, Args const& args, std::wstring const* hash) {
    for (auto const& piece : pieces) {
        switch (piece.kind) {
        case Piece::Kind::Text: out += piece.text; break;
        case Piece::Kind::Hash: if (hash) out += *hash; break;
        case Piece::Kind::Value:
            if (auto arg = Find(args, piece.text)) {
                if (arg->kind == Arg::Kind::Date)
                    out += std::to_wstring(arg->year) + L"-" + Pad2(arg->month) + L"-" + Pad2(arg->day);
                else
                    out += arg->text;
            }
            break;
        case Piece::Kind::Plural: {
            auto [value, shown] = NumberOf(Find(args, piece.text));
            std::wstring exact = L"=" + std::wstring(Wide(R::Number(value)));
            std::wstring category(Wide(PluralCategory(language, value)));
            std::vector<Piece> const* chosen = nullptr;
            for (std::wstring const& wanted : {exact, category, std::wstring(L"other")})
                for (auto const& [selector, branch] : piece.branches)
                    if (!chosen && selector == wanted) chosen = &branch;
            if (chosen) Write(out, *chosen, language, args, &shown);
            break;
        }
        case Piece::Kind::Date:
            if (auto arg = Find(args, piece.text); arg && arg->kind == Arg::Kind::Date)
                out += FormatDate(piece.pattern, arg->year, arg->month, arg->day);
            break;
        case Piece::Kind::Duration:
            out += FormatDuration(piece.pattern, NumberOf(Find(args, piece.text)).first);
            break;
        }
    }
}

static winrt::hstring Format(winrt::hstring const& source, Args const& args) {
    Parser parser{std::wstring_view(source)};
    auto pieces = parser.Message(false);
    std::wstring out;
    Write(out, pieces, Language(), args, nullptr);
    return winrt::hstring(out);
}

Arg ArgOf(Value const& value) {
    Arg arg(R::Plain(value));
    if (value.kind == Value::Kind::Int || value.kind == Value::Kind::Float) {
        arg.kind = Arg::Kind::Number;
        arg.number = R::AsDouble(value);
    }
    return arg;
}

Arg DateArg(Value const& value) {
    Arg arg;
    arg.kind = Arg::Kind::Date;
    if (value.kind == Value::Kind::Record && value.Items().size() >= 3) {
        arg.year = value.Items()[0].i;
        arg.month = value.Items()[1].i;
        arg.day = value.Items()[2].i;
    }
    return arg;
}

/// An argument of a field a label shows, by the field's type.
static Arg FieldArg(Value const& value, BType const& type) {
    if (type.kind == BType::Kind::Enum) return Arg(Display(value, type.name.c_str()));
    if (type.kind == BType::Kind::Record && type.name == "CalendarDate") return DateArg(value);
    return ArgOf(value);
}

winrt::hstring Fmt(std::string_view key, std::initializer_list<std::pair<std::string_view, Arg>> args) {
    Args named;
    named.reserve(args.size());
    for (auto const& [name, value] : args) named.emplace_back(std::string(name), value);
    return Format(Tr(key), named);
}

winrt::hstring Autonym(std::string const& tag) {
    if (tag == "zh-Hans") return L"简体中文";
    if (tag == "zh-Hant") return L"繁體中文";
    try {
        auto name = winrt::Windows::Globalization::Language(Wide(tag)).NativeName();
        if (!name.empty()) return name;
    } catch (...) {
    }
    return Wide(tag);
}

winrt::hstring Label(char const* enumName, uint32_t variant) {
    if (!Host::catalog) return L"";
    auto found = Host::catalog->types.enums.find(enumName);
    if (found == Host::catalog->types.enums.end() || variant >= found->second.size()) return L"";
    auto const& def = found->second[variant];
    auto text = Tr(std::string(enumName) + "." + def.name);
    // Without a value the fields a label shows stay empty.
    return def.shown.empty() ? text : Format(text, {});
}

winrt::hstring Display(Value const& value, char const* enumName) {
    if (value.kind != Value::Kind::Enum || !enumName) return R::Plain(value);
    if (!Host::catalog) return L"";
    auto found = Host::catalog->types.enums.find(enumName);
    if (found == Host::catalog->types.enums.end() || value.variant >= found->second.size()) return L"";
    auto const& def = found->second[value.variant];
    auto text = Tr(std::string(enumName) + "." + def.name);
    if (def.shown.empty()) return text;
    // A label that shows the variant's fields fills them in.
    Args args;
    auto const& fields = value.Items();
    for (auto const& [name, index] : def.shown)
        if (index < fields.size() && index < def.fields.size()) args.emplace_back(name, FieldArg(fields[index], def.fields[index]));
    return Format(text, args);
}

}

// ---------------------------------------------------------------------------
// Host

namespace Host {

constexpr UINT kRun = WM_APP + 1;
constexpr UINT kActivate = WM_APP + 2;
/// `WM_COPYDATA` of a later launch: the files it was opened with.
constexpr ULONG_PTR kOpenFiles = 0x4245524E;

static HWND window = nullptr;
static std::mutex lock;
static std::vector<std::function<void()>> pending;
static std::unordered_map<UINT_PTR, std::function<void()>> timers;
static UINT_PTR nextTimer = 1;
static std::vector<Cell<Value>> engine;
static uint64_t revision = 0;
static uint64_t nextToken = 1;
struct Reply {
    Done done;
    std::function<void(Failure const&)> failed;
};
static std::unordered_map<uint64_t, Reply> replies;

static void Drain() {
    std::vector<std::function<void()>> work;
    {
        std::lock_guard guard(lock);
        work.swap(pending);
    }
    auto began = std::chrono::steady_clock::now();
    for (auto& item : work) {
        try { item(); } catch (...) { ReportCurrent("posted work"); }
    }
    working += std::chrono::duration<double, std::milli>(std::chrono::steady_clock::now() - began).count();
}

static LRESULT CALLBACK WindowProc(HWND hwnd, UINT message, WPARAM wparam, LPARAM lparam) {
    switch (message) {
    case kRun:
#if BERN_WITH_WINUI && BERN_PARALLEL_ENGINE
        if (InitialEngine::Pending()) return 0;
#endif
        Drain();
        return 0;
    case kActivate:
#if BERN_WITH_WINUI && BERN_PARALLEL_ENGINE
        if (InitialEngine::Pending()) {
            Post([] { if (onActivate) onActivate(); });
            return 0;
        }
#endif
        if ((InSendMessageEx(nullptr) & ISMEX_SEND) == 0) {
            if (onActivate) {
                try { onActivate(); } catch (...) { ReportCurrent("activate"); }
            }
        } else {
            Post([] { if (onActivate) onActivate(); });
        }
        return 0;
    case WM_COPYDATA: {
        auto data = reinterpret_cast<COPYDATASTRUCT const*>(lparam);
        if (!data || data->dwData != kOpenFiles || !data->lpData) return FALSE;
        std::string text(static_cast<char const*>(data->lpData), data->cbData);
        std::vector<std::string> urls;
        for (size_t start = 0; start < text.size();) {
            auto end = text.find('\n', start);
            if (end == std::string::npos) end = text.size();
            if (end > start) urls.push_back(text.substr(start, end - start));
            start = end + 1;
        }
        Post([urls] {
            for (auto const& url : urls) openedFiles.push_back(url);
            if (onOpen) onOpen(urls);
        });
        return TRUE;
    }
    case WM_TIMER: {
        KillTimer(hwnd, wparam);
        auto found = timers.find(wparam);
        if (found != timers.end()) {
            auto work = std::move(found->second);
            timers.erase(found);
            try { work(); } catch (...) { ReportCurrent("timer"); }
        }
        return 0;
    }
    }
    return DefWindowProcW(hwnd, message, wparam, lparam);
}

std::string FileUrl(std::wstring const& path) {
    std::wstring url(4096, L'\0');
    DWORD length = static_cast<DWORD>(url.size());
    if (FAILED(UrlCreateFromPathW(path.c_str(), url.data(), &length, 0))) return {};
    url.resize(length);
    return Utf8(winrt::hstring(url));
}

static int HexDigit(char c) {
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return 10 + (c - 'a');
    if (c >= 'A' && c <= 'F') return 10 + (c - 'A');
    return -1;
}

static bool EqualsAsciiIgnoreCase(std::string_view a, std::string_view b) {
    if (a.size() != b.size()) return false;
    for (size_t i = 0; i < a.size(); ++i) {
        unsigned char ca = static_cast<unsigned char>(a[i]);
        unsigned char cb = static_cast<unsigned char>(b[i]);
        if (ca >= 'A' && ca <= 'Z') ca = static_cast<unsigned char>(ca - 'A' + 'a');
        if (cb >= 'A' && cb <= 'Z') cb = static_cast<unsigned char>(cb - 'A' + 'a');
        if (ca != cb) return false;
    }
    return true;
}

static std::string PercentDecodeBytes(std::string_view text) {
    std::string decoded;
    decoded.reserve(text.size());
    for (size_t i = 0; i < text.size();) {
        if (text[i] == '%' && i + 2 < text.size()) {
            int hi = HexDigit(text[i + 1]);
            int lo = HexDigit(text[i + 2]);
            if (hi >= 0 && lo >= 0) {
                decoded.push_back(static_cast<char>((hi << 4) | lo));
                i += 3;
                continue;
            }
        }
        decoded.push_back(text[i]);
        ++i;
    }
    return decoded;
}

static std::optional<std::wstring> Utf8ToWideStrict(std::string_view bytes) {
    if (bytes.empty()) return std::wstring();
    if (bytes.find('\0') != std::string_view::npos) return std::nullopt;
    if (bytes.size() > static_cast<size_t>(INT_MAX)) return std::nullopt;
    int byteCount = static_cast<int>(bytes.size());
    int wideCount = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, bytes.data(), byteCount, nullptr, 0);
    if (wideCount <= 0) return std::nullopt;
    std::wstring result(static_cast<size_t>(wideCount), L'\0');
    int written = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, bytes.data(), byteCount, result.data(), wideCount);
    if (written != wideCount) return std::nullopt;
    return result;
}

std::optional<std::wstring> FilePath(std::string const& url) {
    std::string_view view(url);
    if (view.size() < 5 || !EqualsAsciiIgnoreCase(view.substr(0, 5), "file:")) {
        return std::nullopt;
    }
    std::string_view rest = view.substr(5);
    size_t cut = rest.find_first_of("?#");
    if (cut != std::string_view::npos) {
        rest = rest.substr(0, cut);
    }
    std::string_view host;
    std::string_view rawPath;
    if (rest.size() >= 2 && rest[0] == '/' && rest[1] == '/') {
        std::string_view authority = rest.substr(2);
        size_t slash = authority.find('/');
        if (slash == std::string_view::npos) {
            return std::nullopt;
        }
        host = authority.substr(0, slash);
        rawPath = authority.substr(slash);
    } else {
        rawPath = rest;
    }
    if (rawPath.empty() || rawPath[0] != '/') {
        return std::nullopt;
    }
    auto widePath = Utf8ToWideStrict(PercentDecodeBytes(rawPath));
    if (!widePath) return std::nullopt;
    for (wchar_t& ch : *widePath) {
        if (ch == L'/') ch = L'\\';
    }
    bool local = host.empty() || EqualsAsciiIgnoreCase(host, "localhost");
    if (!local) {
        auto wideHost = Utf8ToWideStrict(PercentDecodeBytes(host));
        if (!wideHost || wideHost->empty()) return std::nullopt;
        return L"\\\\" + *wideHost + *widePath;
    }
    // `\C:\dir` loses the root slash before the drive.
    if (widePath->size() >= 3
        && (((*widePath)[1] >= L'a' && (*widePath)[1] <= L'z')
            || ((*widePath)[1] >= L'A' && (*widePath)[1] <= L'Z'))
        && (*widePath)[2] == L':') {
        return widePath->substr(1);
    }
    return *widePath;
}

/// The files on this process's command line, as `file:` URLs.
static std::vector<std::string> CommandLineFiles() {
    std::vector<std::string> urls;
    int count = 0;
    LPWSTR* arguments = CommandLineToArgvW(GetCommandLineW(), &count);
    if (!arguments) return urls;
    for (int i = 1; i < count; ++i) {
        std::wstring argument = arguments[i];
        if (argument.empty() || argument[0] == L'-' || argument[0] == L'/') continue;
        wchar_t full[MAX_PATH * 4];
        DWORD length = GetFullPathNameW(argument.c_str(), MAX_PATH * 4, full, nullptr);
        if (length == 0 || length >= MAX_PATH * 4) continue;
        if (GetFileAttributesW(full) == INVALID_FILE_ATTRIBUTES) continue;
        if (auto url = FileUrl(full); !url.empty()) urls.push_back(url);
    }
    LocalFree(arguments);
    return urls;
}

/// Whether `--at-login` is on this process's command line.
static bool CommandLineAtLogin() {
    int count = 0;
    LPWSTR* arguments = CommandLineToArgvW(GetCommandLineW(), &count);
    if (!arguments) return false;
    bool found = false;
    for (int i = 1; i < count; ++i) found = found || wcscmp(arguments[i], L"--at-login") == 0;
    LocalFree(arguments);
    return found;
}

bool Claim(std::string const& bundleId) {
    openedFiles = CommandLineFiles();
    atLogin = CommandLineAtLogin();
    auto className = L"BernHost." + std::wstring(Wide(bundleId));
    auto mutexName = L"Local\\Bern." + std::wstring(Wide(bundleId));
    CreateMutexW(nullptr, TRUE, mutexName.c_str());
    if (GetLastError() == ERROR_ALREADY_EXISTS) {
        if (atLogin) return false;
        // Another instance runs: let it come to the front and show itself.
        for (int attempt = 0; attempt < 50; ++attempt) {
            if (HWND other = FindWindowExW(HWND_MESSAGE, nullptr, className.c_str(), nullptr)) {
                DWORD process = 0;
                GetWindowThreadProcessId(other, &process);
                if (process) AllowSetForegroundWindow(process);
                if (!openedFiles.empty()) {
                    std::string text;
                    for (auto const& url : openedFiles) text += url + "\n";
                    COPYDATASTRUCT data{kOpenFiles, static_cast<DWORD>(text.size()), text.data()};
                    SendMessageTimeoutW(other, WM_COPYDATA, 0, reinterpret_cast<LPARAM>(&data), SMTO_ABORTIFHUNG, 2000, nullptr);
                }
                PostMessageW(other, kActivate, 0, 0);
                break;
            }
            Sleep(100);
        }
        return false;
    }
    WNDCLASSEXW type{sizeof(type)};
    type.lpfnWndProc = WindowProc;
    type.hInstance = GetModuleHandleW(nullptr);
    type.lpszClassName = className.c_str();
    RegisterClassExW(&type);
    window = CreateWindowExW(0, className.c_str(), L"", 0, 0, 0, 0, 0, HWND_MESSAGE, nullptr, type.hInstance, nullptr);
    return true;
}

HWND Window() { return window; }

void Post(std::function<void()> work) {
    {
        std::lock_guard guard(lock);
        pending.push_back(std::move(work));
    }
    if (window) PostMessageW(window, kRun, 0, 0);
}

void After(std::chrono::milliseconds delay, std::function<void()> work) {
    if (!window) return;
    auto id = nextTimer++;
    timers[id] = std::move(work);
    SetTimer(window, id, static_cast<UINT>((std::max)(delay.count(), static_cast<long long>(USER_TIMER_MINIMUM))), nullptr);
}

Bytes Take(BernBuffer buffer) {
    Bytes bytes;
    if (buffer.ptr && buffer.len) bytes.assign(buffer.ptr, buffer.ptr + buffer.len);
    if (buffer.ptr) bern_buffer_free(buffer);
    return bytes;
}

std::optional<Failure> Status(Bytes const& bytes, Reader& reader) {
    if (bytes.empty()) return Failure{"invalid_reply", "empty reply"};
    if (reader.U8() == 0) return std::nullopt;
    Failure failure;
    failure.code = reader.Text();
    failure.message = reader.Text();
    return failure;
}

static Bytes Copy(uint8_t const* bytes, size_t len) {
    return bytes && len ? Bytes(bytes, bytes + len) : Bytes();
}

static void ReceiveState(Bytes const& bytes) {
    uint64_t traceStart = bern::Trace::Enabled() ? bern::Trace::Now() : 0;
    uint32_t fieldCount = 0;
    try {
        Reader reader(bytes);
        auto next = reader.U64();
        if (next < revision) return;
        revision = next;
        auto count = reader.U32();
        fieldCount = count;
        std::vector<std::pair<uint32_t, Value>> changes;
        for (uint32_t i = 0; i < count; ++i) {
            auto field = reader.U32();
            if (field >= catalog->state.size()) return;
            bool keyed = field < catalog->stateKeyed.size() && catalog->stateKeyed[field];
            changes.emplace_back(
                field,
                Codec::DecodeStateField(catalog->state[field], keyed, engine[field].Peek(), catalog->types, reader)
            );
        }
        Reactive::Batch([&] {
            for (auto& [field, value] : changes) engine[field].Set(std::move(value));
        });
    } catch (...) {
        ReportCurrent("engine state");
    }
    if (onChange) onChange();
    if (traceStart != 0) {
        uint64_t traceEnd = bern::Trace::Now();
        if (traceEnd > traceStart + 500) bern::Trace::UiSpan("ui.receive_state", traceStart, traceEnd, fieldCount);
    }
}

static void ReceiveReply(uint64_t token, Bytes const& bytes) {
    auto found = replies.find(token);
    if (found == replies.end()) return;
    auto reply = std::move(found->second);
    replies.erase(found);
    std::optional<Failure> failure;
    try {
        Reader reader(bytes);
        auto status = reader.U8();
        reader.U64();
        if (status != 0) failure = Failure{reader.Text(), reader.Text()};
    } catch (...) {
        failure = Failure{"invalid_reply", "malformed reply"};
    }
    if (failure && reply.failed) reply.failed(*failure);
    if (reply.done) reply.done(failure);
    if (onChange) onChange();
}

static void OnState(void*, uint8_t const* bytes, size_t len) {
    Post([data = Copy(bytes, len)] { ReceiveState(data); });
}
static void OnReply(void*, uint64_t token, uint8_t const* bytes, size_t len) {
    Post([token, data = Copy(bytes, len)] { ReceiveReply(token, data); });
}
static void OnSessionRequest(void*, uint64_t request, uint8_t const* bytes, size_t len) {
    Post([request, data = Copy(bytes, len)]() mutable {
        if (onSessionRequest) onSessionRequest(request, std::move(data));
    });
}
static void OnMediaRequest(void*, uint8_t const* bytes, size_t len) {
    Post([data = Copy(bytes, len)] { Media::Request(data); });
}
static void OnMediaState(void*, uint8_t const* bytes, size_t len) {
    Post([data = Copy(bytes, len)] { Media::ReceiveState(data); });
}
static void OnQuery(void*, uint64_t subscription, uint8_t const* bytes, size_t len) {
    Post([subscription, data = Copy(bytes, len)] {
        auto found = queries.find(subscription);
        if (found != queries.end()) {
            auto receive = found->second;
            receive(data);
        }
    });
}

static std::string EncodeBase64(uint8_t const* bytes, size_t len) {
    static char const kTable[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    std::string out;
    out.reserve(((len + 2) / 3) * 4);
    for (size_t i = 0; i < len; i += 3) {
        uint32_t b0 = bytes[i];
        uint32_t b1 = (i + 1 < len) ? bytes[i + 1] : 0;
        uint32_t b2 = (i + 2 < len) ? bytes[i + 2] : 0;
        uint32_t triple = (b0 << 16) | (b1 << 8) | b2;
        out.push_back(kTable[(triple >> 18) & 0x3F]);
        out.push_back(kTable[(triple >> 12) & 0x3F]);
        out.push_back((i + 1 < len) ? kTable[(triple >> 6) & 0x3F] : '=');
        out.push_back((i + 2 < len) ? kTable[triple & 0x3F] : '=');
    }
    return out;
}

static std::optional<std::vector<uint8_t>> DecodeBase64(std::string_view input) {
    std::vector<uint8_t> out;
    out.reserve((input.size() * 3) / 4);
    uint8_t buf[4]{};
    size_t len = 0;
    for (unsigned char c : input) {
        if (c == ' ' || c == '\t' || c == '\r' || c == '\n') continue;
        if (c == '=') {
            buf[len++] = 255;
        } else if (c >= 'A' && c <= 'Z') {
            buf[len++] = static_cast<uint8_t>(c - 'A');
        } else if (c >= 'a' && c <= 'z') {
            buf[len++] = static_cast<uint8_t>(c - 'a' + 26);
        } else if (c >= '0' && c <= '9') {
            buf[len++] = static_cast<uint8_t>(c - '0' + 52);
        } else if (c == '+') {
            buf[len++] = 62;
        } else if (c == '/') {
            buf[len++] = 63;
        } else {
            return std::nullopt;
        }
        if (len == 4) {
            if (buf[0] == 255 || buf[1] == 255) return std::nullopt;
            out.push_back(static_cast<uint8_t>((buf[0] << 2) | (buf[1] >> 4)));
            if (buf[2] != 255) {
                out.push_back(static_cast<uint8_t>((buf[1] << 4) | (buf[2] >> 2)));
                if (buf[3] != 255) out.push_back(static_cast<uint8_t>((buf[2] << 6) | buf[3]));
            }
            len = 0;
        }
    }
    if (len != 0) return std::nullopt;
    return out;
}

static void AppendJsonString(std::string& out, std::string_view value) {
    out.push_back('"');
    for (unsigned char c : value) {
        switch (c) {
            case '"': out.append("\\\""); break;
            case '\\': out.append("\\\\"); break;
            case '\b': out.append("\\b"); break;
            case '\f': out.append("\\f"); break;
            case '\n': out.append("\\n"); break;
            case '\r': out.append("\\r"); break;
            case '\t': out.append("\\t"); break;
            default:
                if (c < 0x20) {
                    char hex[7];
                    std::snprintf(hex, sizeof(hex), "\\u%04x", static_cast<unsigned>(c));
                    out.append(hex);
                } else {
                    out.push_back(static_cast<char>(c));
                }
                break;
        }
    }
    out.push_back('"');
}

static std::optional<std::string> EnumerateSystemFontsJson() {
    winrt::com_ptr<IDWriteFactory> factory;
    if (FAILED(DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED, __uuidof(IDWriteFactory), reinterpret_cast<IUnknown**>(factory.put())))) {
        return std::nullopt;
    }
    winrt::com_ptr<IDWriteFontCollection> collection;
    if (FAILED(factory->GetSystemFontCollection(collection.put(), FALSE)) || !collection) {
        return std::nullopt;
    }
    uint32_t count = collection->GetFontFamilyCount();
    std::string json = "[";
    bool firstEntry = true;
    for (uint32_t i = 0; i < count; ++i) {
        winrt::com_ptr<IDWriteFontFamily> family;
        if (FAILED(collection->GetFontFamily(i, family.put())) || !family) continue;
        winrt::com_ptr<IDWriteLocalizedStrings> names;
        if (FAILED(family->GetFamilyNames(names.put())) || !names) continue;
        uint32_t index = 0;
        BOOL exists = FALSE;
        if (FAILED(names->FindLocaleName(L"en-us", &index, &exists)) || !exists) index = 0;
        uint32_t nameLen = 0;
        if (FAILED(names->GetStringLength(index, &nameLen)) || nameLen == 0) continue;
        std::wstring wideName(nameLen + 1, L'\0');
        if (FAILED(names->GetString(index, wideName.data(), nameLen + 1))) continue;
        wideName.resize(nameLen);

        std::optional<std::string> fontPath;
        winrt::com_ptr<IDWriteFont> font;
        if (family->GetFontCount() > 0 && SUCCEEDED(family->GetFont(0, font.put())) && font) {
            winrt::com_ptr<IDWriteFontFace> face;
            if (SUCCEEDED(font->CreateFontFace(face.put())) && face) {
                uint32_t fileCount = 0;
                if (SUCCEEDED(face->GetFiles(&fileCount, nullptr)) && fileCount > 0) {
                    std::vector<IDWriteFontFile*> rawFiles(fileCount, nullptr);
                    if (SUCCEEDED(face->GetFiles(&fileCount, rawFiles.data())) && rawFiles[0]) {
                        void const* refKey = nullptr;
                        uint32_t refKeySize = 0;
                        winrt::com_ptr<IDWriteFontFileLoader> loader;
                        if (SUCCEEDED(rawFiles[0]->GetReferenceKey(&refKey, &refKeySize))
                            && SUCCEEDED(rawFiles[0]->GetLoader(loader.put())) && loader) {
                            if (auto local = loader.try_as<IDWriteLocalFontFileLoader>()) {
                                uint32_t pathLen = 0;
                                if (SUCCEEDED(local->GetFilePathLengthFromKey(refKey, refKeySize, &pathLen)) && pathLen > 0) {
                                    std::wstring widePath(pathLen + 1, L'\0');
                                    if (SUCCEEDED(local->GetFilePathFromKey(refKey, refKeySize, widePath.data(), pathLen + 1))) {
                                        widePath.resize(pathLen);
                                        fontPath = Utf8(winrt::hstring(widePath));
                                    }
                                }
                            }
                        }
                    }
                    for (auto* f : rawFiles) {
                        if (f) f->Release();
                    }
                }
            }
        }
        if (!firstEntry) json.push_back(',');
        firstEntry = false;
        json.append("{\"family\":");
        AppendJsonString(json, Utf8(winrt::hstring(wideName)));
        json.append(",\"path\":");
        if (fontPath) AppendJsonString(json, *fontPath);
        else json.append("null");
        json.push_back('}');
    }
    json.push_back(']');
    return json;
}

struct RegisteredCustomFont {
    std::wstring pathKey;
    std::vector<std::pair<std::wstring, std::wstring>> mappings;
};

static std::mutex customFontLock;
static std::vector<RegisteredCustomFont> registeredCustomFonts;
static std::unordered_map<std::wstring, std::wstring> customFontSources;

static void RebuildCustomFontSourcesLocked() {
    customFontSources.clear();
    for (auto const& entry : registeredCustomFonts) {
        for (auto const& [key, source] : entry.mappings) {
            if (!key.empty()) customFontSources[key] = source;
        }
    }
}

static std::wstring LowercaseWide(std::wstring_view input) {
    std::wstring out;
    out.reserve(input.size());
    for (wchar_t ch : input) out.push_back(static_cast<wchar_t>(std::towlower(ch)));
    return out;
}

static std::wstring TrimWide(std::wstring_view input) {
    while (!input.empty() && std::iswspace(input.front())) input.remove_prefix(1);
    while (!input.empty() && std::iswspace(input.back())) input.remove_suffix(1);
    return std::wstring(input);
}

static std::wstring NormalizeFontFilePath(std::wstring const& raw) {
    if (raw.empty()) return {};
    DWORD needed = GetFullPathNameW(raw.c_str(), 0, nullptr, nullptr);
    std::wstring path = raw;
    if (needed > 0) {
        std::wstring buf(needed, L'\0');
        DWORD written = GetFullPathNameW(raw.c_str(), needed, buf.data(), nullptr);
        if (written > 0 && written < needed) {
            buf.resize(written);
            path = std::move(buf);
        }
    }
    if (path.rfind(L"\\\\?\\UNC\\", 0) == 0) {
        path = L"\\\\" + path.substr(8);
    } else if (path.rfind(L"\\\\?\\", 0) == 0) {
        path = path.substr(4);
    }
    return path;
}

winrt::hstring ResolveFontSource(winrt::hstring const& name) {
    std::wstring trimmed = TrimWide(std::wstring_view(name));
    if (trimmed.empty()) return winrt::hstring();
    std::wstring key = LowercaseWide(trimmed);
    std::lock_guard guard(customFontLock);
    if (auto it = customFontSources.find(key); it != customFontSources.end()) {
        return winrt::hstring(it->second);
    }
    return winrt::hstring(trimmed);
}

static std::optional<std::string> RegisterFontFileJson(std::wstring const& rawPath) {
    std::wstring path = NormalizeFontFilePath(rawPath);
    if (path.empty()) return std::nullopt;
    DWORD attrs = GetFileAttributesW(path.c_str());
    if (attrs == INVALID_FILE_ATTRIBUTES || (attrs & FILE_ATTRIBUTE_DIRECTORY) != 0) {
        return std::nullopt;
    }
    winrt::com_ptr<IDWriteFactory5> factory5;
    if (FAILED(DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED, __uuidof(IDWriteFactory5),
            reinterpret_cast<IUnknown**>(factory5.put())))
        || !factory5) {
        return std::nullopt;
    }
    winrt::com_ptr<IDWriteFontFile> fontFile;
    if (FAILED(factory5->CreateFontFileReference(path.c_str(), nullptr, fontFile.put())) || !fontFile) {
        return std::nullopt;
    }
    winrt::com_ptr<IDWriteFontSetBuilder1> builder;
    if (FAILED(factory5->CreateFontSetBuilder(builder.put())) || !builder) {
        return std::nullopt;
    }
    if (FAILED(builder->AddFontFile(fontFile.get()))) {
        return std::nullopt;
    }
    winrt::com_ptr<IDWriteFontSet> fontSet;
    if (FAILED(builder->CreateFontSet(fontSet.put())) || !fontSet) {
        return std::nullopt;
    }

    auto readStrings = [](IDWriteLocalizedStrings* strings, std::wstring& primary, std::vector<std::wstring>& allNames) {
        primary.clear();
        allNames.clear();
        if (!strings) return;
        uint32_t count = strings->GetCount();
        if (count == 0) return;
        uint32_t preferredIndex = 0;
        BOOL exists = FALSE;
        if (FAILED(strings->FindLocaleName(L"en-us", &preferredIndex, &exists)) || !exists) {
            preferredIndex = 0;
        }
        auto readAt = [&](uint32_t idx) -> std::wstring {
            uint32_t len = 0;
            if (FAILED(strings->GetStringLength(idx, &len)) || len == 0) return {};
            std::wstring value(len + 1, L'\0');
            if (FAILED(strings->GetString(idx, value.data(), len + 1))) return {};
            value.resize(len);
            return TrimWide(value);
        };
        primary = readAt(preferredIndex);
        for (uint32_t i = 0; i < count; ++i) {
            auto value = readAt(i);
            if (!value.empty()) {
                if (primary.empty()) primary = value;
                allNames.push_back(std::move(value));
            }
        }
    };

    uint32_t faceCount = fontSet->GetFontCount();
    std::vector<std::wstring> families;
    std::unordered_set<std::wstring> seen;
    std::vector<std::pair<std::wstring, std::wstring>> mappings;
    for (uint32_t i = 0; i < faceCount; ++i) {
        std::wstring preferredPrimary;
        std::vector<std::wstring> preferredAll;
        BOOL prefExists = FALSE;
        winrt::com_ptr<IDWriteLocalizedStrings> prefStrings;
        if (SUCCEEDED(fontSet->GetPropertyValues(i, DWRITE_FONT_PROPERTY_ID_PREFERRED_FAMILY_NAME, &prefExists, prefStrings.put()))
            && prefExists && prefStrings) {
            readStrings(prefStrings.get(), preferredPrimary, preferredAll);
        }

        std::wstring win32Primary;
        std::vector<std::wstring> win32All;
        BOOL win32Exists = FALSE;
        winrt::com_ptr<IDWriteLocalizedStrings> win32Strings;
        if (SUCCEEDED(fontSet->GetPropertyValues(i, DWRITE_FONT_PROPERTY_ID_WIN32_FAMILY_NAME, &win32Exists, win32Strings.put()))
            && win32Exists && win32Strings) {
            readStrings(win32Strings.get(), win32Primary, win32All);
        }

        std::wstring primary = !preferredPrimary.empty() ? preferredPrimary : win32Primary;
        if (primary.empty()) continue;

        std::wstring source = path + L"#" + primary;
        std::wstring primaryKey = LowercaseWide(primary);
        if (seen.insert(primaryKey).second) {
            families.push_back(primary);
        }
        mappings.emplace_back(primaryKey, source);
        for (auto const& alias : preferredAll) {
            mappings.emplace_back(LowercaseWide(alias), source);
        }
        for (auto const& alias : win32All) {
            mappings.emplace_back(LowercaseWide(alias), source);
        }
    }
    if (families.empty()) return std::nullopt;

    {
        std::wstring pathKey = LowercaseWide(path);
        std::lock_guard guard(customFontLock);
        std::erase_if(registeredCustomFonts, [&](RegisteredCustomFont const& entry) {
            return entry.pathKey == pathKey;
        });
        registeredCustomFonts.push_back(RegisteredCustomFont{
            std::move(pathKey),
            std::move(mappings),
        });
        RebuildCustomFontSourcesLocked();
    }

    std::string json = "[";
    for (size_t i = 0; i < families.size(); ++i) {
        if (i > 0) json.push_back(',');
        AppendJsonString(json, Utf8(winrt::hstring(families[i])));
    }
    json.push_back(']');
    return json;
}

static bool UnregisterFontFile(std::wstring const& rawPath) {
    std::wstring path = NormalizeFontFilePath(rawPath);
    if (path.empty()) return false;
    std::wstring targetKey = LowercaseWide(path);
    std::lock_guard guard(customFontLock);
    std::erase_if(registeredCustomFonts, [&](RegisteredCustomFont const& entry) {
        return entry.pathKey == targetKey;
    });
    RebuildCustomFontSourcesLocked();
    return true;
}

static bool IsLoopbackHttpUrl(std::string_view url) {
    for (char c : url) {
        unsigned char uc = static_cast<unsigned char>(c);
        if (uc <= 0x20 || uc == 0x7f || c == '\\') return false;
    }
    if (!url.starts_with("http://")) return false;
    auto rest = url.substr(7);
    auto end = rest.find_first_of("/?#");
    auto authority = (end == std::string_view::npos) ? rest : rest.substr(0, end);
    if (authority.empty() || authority.find('@') != std::string_view::npos) return false;
    std::string_view host;
    std::string_view port;
    if (authority.starts_with("[::1]")) {
        host = authority.substr(0, 5);
        port = authority.substr(5);
    } else {
        auto colon = authority.find(':');
        if (colon == std::string_view::npos) {
            host = authority;
        } else {
            host = authority.substr(0, colon);
            port = authority.substr(colon);
        }
    }
    auto isLocalhost = [](std::string_view h) {
        if (h.size() != 9) return false;
        constexpr std::string_view target = "localhost";
        for (size_t i = 0; i < 9; ++i) {
            unsigned char c = static_cast<unsigned char>(h[i]);
            if (c >= 'A' && c <= 'Z') c = static_cast<unsigned char>(c - 'A' + 'a');
            if (c != static_cast<unsigned char>(target[i])) return false;
        }
        return true;
    };
    if (host != "127.0.0.1" && host != "[::1]" && !isLocalhost(host)) return false;
    if (port.empty()) return true;
    if (port.size() < 2 || port[0] != ':') return false;
    uint32_t value = 0;
    for (size_t i = 1; i < port.size(); ++i) {
        unsigned char c = static_cast<unsigned char>(port[i]);
        if (c < '0' || c > '9') return false;
        value = value * 10 + (c - '0');
        if (value > 65535) return false;
    }
    return value >= 1;
}

/// The engine's platform requests, from any of its threads: HTTPS and loopback
/// HTTP links, clipboard text and PNG images, DirectWrite system font
/// enumeration, file reveal/open, and `make_default_opener`.
static int32_t OnPlatformRequest(
    void*, uint8_t const* operation, size_t operationLen,
    uint8_t const* first, size_t firstLen, uint8_t const*, size_t,
    void* replyCtx, BernPlatformReply reply
) {
    auto writeReply = [&](std::string_view value) {
        if (reply && !value.empty()) {
            reply(replyCtx, reinterpret_cast<uint8_t const*>(value.data()), value.size());
        }
    };
    std::string_view name(reinterpret_cast<char const*>(operation), operationLen);
    if (name == "can_open_https" || name == "open_https") {
        auto text = std::string(reinterpret_cast<char const*>(first), firstLen);
        if (!text.starts_with("https://") || text.find('\0') != std::string::npos) return 1;
        DWORD length = 0;
        AssocQueryStringW(ASSOCF_IS_PROTOCOL, ASSOCSTR_PROGID, L"https", nullptr, nullptr, &length);
        if (length <= 1) return 1;
        if (name == "can_open_https") return 0;
        // Run ShellExecuteExW on the UI STA thread so it never executes on an
        // uninitialized engine thread or stalls engine commands.
        Post([url = std::wstring(Wide(text))] {
            SHELLEXECUTEINFOW open{sizeof(open)};
            open.fMask = SEE_MASK_FLAG_NO_UI;
            open.lpVerb = L"open";
            open.lpFile = url.c_str();
            open.nShow = SW_SHOWNORMAL;
            ShellExecuteExW(&open);
        });
        return 0;
    }
    if (name == "can_open_local_http" || name == "open_local_http") {
        auto text = std::string(reinterpret_cast<char const*>(first), firstLen);
        if (!IsLoopbackHttpUrl(text)) return 1;
        DWORD length = 0;
        AssocQueryStringW(ASSOCF_IS_PROTOCOL, ASSOCSTR_PROGID, L"http", nullptr, nullptr, &length);
        if (length <= 1) return 1;
        if (name == "can_open_local_http") return 0;
        Post([url = std::wstring(Wide(text))] {
            SHELLEXECUTEINFOW open{sizeof(open)};
            open.fMask = SEE_MASK_FLAG_NO_UI;
            open.lpVerb = L"open";
            open.lpFile = url.c_str();
            open.nShow = SW_SHOWNORMAL;
            ShellExecuteExW(&open);
        });
        return 0;
    }
    if (name == "make_default_opener") {
        Post([] {
            auto page = L"ms-settings:defaultapps?registeredAppUser=" + std::wstring(Wide(catalog->bundleId));
            ShellExecuteW(nullptr, L"open", page.c_str(), nullptr, nullptr, SW_SHOWNORMAL);
        });
        return 0;
    }
    if (name == "open_path") {
        auto path = std::wstring(Wide(std::string(reinterpret_cast<char const*>(first), firstLen)));
        if (path.empty() || GetFileAttributesW(path.c_str()) == INVALID_FILE_ATTRIBUTES) return 3;
        Post([path = std::move(path)] {
            ShellExecuteW(nullptr, L"open", path.c_str(), nullptr, nullptr, SW_SHOWNORMAL);
        });
        return 0;
    }
    if (name == "reveal_path") {
        auto path = std::wstring(Wide(std::string(reinterpret_cast<char const*>(first), firstLen)));
        if (path.empty() || GetFileAttributesW(path.c_str()) == INVALID_FILE_ATTRIBUTES) return 3;
        Post([path = std::move(path)] {
            PIDLIST_ABSOLUTE pidl = nullptr;
            if (SUCCEEDED(SHParseDisplayName(path.c_str(), nullptr, &pidl, 0, nullptr)) && pidl) {
                SHOpenFolderAndSelectItems(pidl, 0, nullptr, 0);
                CoTaskMemFree(pidl);
            } else {
                auto args = L"/select,\"" + path + L"\"";
                ShellExecuteW(nullptr, L"open", L"explorer.exe", args.c_str(), nullptr, SW_SHOWNORMAL);
            }
        });
        return 0;
    }
    if (name == "system_fonts") {
        auto json = EnumerateSystemFontsJson();
        if (!json) return 3;
        writeReply(*json);
        return 0;
    }
    if (name == "register_font") {
        auto path = std::wstring(Wide(std::string(reinterpret_cast<char const*>(first), firstLen)));
        auto json = RegisterFontFileJson(path);
        if (!json) return 3;
        writeReply(*json);
        return 0;
    }
    if (name == "unregister_font") {
        auto path = std::wstring(Wide(std::string(reinterpret_cast<char const*>(first), firstLen)));
        if (!UnregisterFontFile(path)) return 3;
        return 0;
    }
    auto isUiThread = []() -> bool {
        return window && GetWindowThreadProcessId(window, nullptr) == GetCurrentThreadId();
    };
    if (name == "copy_image") {
        if (isUiThread()) return 3;
        auto decoded = DecodeBase64(std::string_view(reinterpret_cast<char const*>(first), firstLen));
        if (!decoded || decoded->empty()) return 3;
        struct SyncReply {
            std::mutex lock;
            std::condition_variable cv;
            bool done = false;
            int32_t status = 0;
        };
        auto sync = std::make_shared<SyncReply>();
        Post([bytes = std::move(*decoded), sync] {
            using namespace winrt::Windows::ApplicationModel::DataTransfer;
            using namespace winrt::Windows::Storage::Streams;
            int32_t status = 0;
            try {
                InMemoryRandomAccessStream pngStream;
                DataWriter writer(pngStream);
                writer.WriteBytes(bytes);
                writer.StoreAsync().get();
                writer.FlushAsync().get();
                writer.DetachStream();
                pngStream.Seek(0);

                InMemoryRandomAccessStream bmpStream;
                DataWriter bmpWriter(bmpStream);
                bmpWriter.WriteBytes(bytes);
                bmpWriter.StoreAsync().get();
                bmpWriter.FlushAsync().get();
                bmpWriter.DetachStream();
                bmpStream.Seek(0);

                DataPackage package;
                package.SetBitmap(RandomAccessStreamReference::CreateFromStream(bmpStream));
                package.SetData(L"PNG", pngStream);
                Clipboard::SetContent(package);
                Clipboard::Flush();
            } catch (winrt::hresult_error const& error) {
                Report("clipboard image: " + Utf8(error.message()));
                status = 3;
            }
            {
                std::lock_guard guard(sync->lock);
                sync->status = status;
                sync->done = true;
            }
            sync->cv.notify_one();
        });
        std::unique_lock guard(sync->lock);
        if (!sync->cv.wait_for(guard, std::chrono::seconds(5), [&] { return sync->done; })) {
            return 3;
        }
        return sync->status;
    }
    if (name == "has_clipboard_image") {
        auto checkSync = []() -> bool {
            using namespace winrt::Windows::ApplicationModel::DataTransfer;
            try {
                auto content = Clipboard::GetContent();
                return content && (content.Contains(L"PNG") || content.Contains(StandardDataFormats::Bitmap()));
            } catch (winrt::hresult_error const&) {
                return false;
            }
        };
        if (isUiThread()) {
            writeReply(checkSync() ? "1" : "0");
            return 0;
        }
        struct SyncReply {
            std::mutex lock;
            std::condition_variable cv;
            bool done = false;
            bool has = false;
        };
        auto sync = std::make_shared<SyncReply>();
        Post([sync, checkSync] {
            bool has = checkSync();
            {
                std::lock_guard guard(sync->lock);
                sync->has = has;
                sync->done = true;
            }
            sync->cv.notify_one();
        });
        std::unique_lock guard(sync->lock);
        bool finished = sync->cv.wait_for(guard, std::chrono::seconds(5), [&] { return sync->done; });
        writeReply(finished && sync->has ? "1" : "0");
        return 0;
    }
    if (name == "read_clipboard_image") {
        if (isUiThread()) return 3;
        struct SyncReply {
            std::mutex lock;
            std::condition_variable cv;
            bool done = false;
            int32_t status = 0;
            std::string payload;
        };
        auto sync = std::make_shared<SyncReply>();
        Post([sync] {
            using namespace winrt::Windows::ApplicationModel::DataTransfer;
            using namespace winrt::Windows::Graphics::Imaging;
            using namespace winrt::Windows::Storage::Streams;
            int32_t status = 0;
            std::string encoded;
            try {
                auto content = Clipboard::GetContent();
                std::vector<uint8_t> pngBytes;
                if (content && content.Contains(L"PNG")) {
                    auto data = content.GetDataAsync(L"PNG").get();
                    if (auto stream = data.try_as<IRandomAccessStream>()) {
                        stream.Seek(0);
                        uint64_t size = stream.Size();
                        if (size > 0 && size <= 64u * 1024u * 1024u) {
                            DataReader reader(stream.GetInputStreamAt(0));
                            reader.LoadAsync(static_cast<uint32_t>(size)).get();
                            pngBytes.resize(static_cast<size_t>(size));
                            reader.ReadBytes(pngBytes);
                        }
                    }
                } else if (content && content.Contains(StandardDataFormats::Bitmap())) {
                    auto ref = content.GetBitmapAsync().get();
                    if (ref) {
                        auto inStream = ref.OpenReadAsync().get();
                        auto decoder = BitmapDecoder::CreateAsync(inStream).get();
                        auto bitmap = decoder.GetSoftwareBitmapAsync().get();
                        InMemoryRandomAccessStream outStream;
                        auto encoder = BitmapEncoder::CreateAsync(BitmapEncoder::PngEncoderId(), outStream).get();
                        encoder.SetSoftwareBitmap(bitmap);
                        encoder.FlushAsync().get();
                        uint64_t size = outStream.Size();
                        if (size > 0 && size <= 64u * 1024u * 1024u) {
                            DataReader reader(outStream.GetInputStreamAt(0));
                            reader.LoadAsync(static_cast<uint32_t>(size)).get();
                            pngBytes.resize(static_cast<size_t>(size));
                            reader.ReadBytes(pngBytes);
                        }
                    }
                }
                if (!pngBytes.empty()) {
                    encoded = EncodeBase64(pngBytes.data(), pngBytes.size());
                }
            } catch (winrt::hresult_error const&) {
                status = 0;
            }
            {
                std::lock_guard guard(sync->lock);
                sync->status = status;
                sync->payload = std::move(encoded);
                sync->done = true;
            }
            sync->cv.notify_one();
        });
        std::unique_lock guard(sync->lock);
        if (!sync->cv.wait_for(guard, std::chrono::seconds(5), [&] { return sync->done; })) {
            return 3;
        }
        if (sync->status == 0 && !sync->payload.empty()) writeReply(sync->payload);
        return sync->status;
    }
    if (name != "copy_text") return 1;
    Post([text = std::string(reinterpret_cast<char const*>(first), firstLen)] {
        using namespace winrt::Windows::ApplicationModel::DataTransfer;
        try {
            DataPackage package;
            package.SetText(Wide(text));
            Clipboard::SetContent(package);
            Clipboard::Flush();
        } catch (winrt::hresult_error const& error) {
            Report("clipboard: " + Utf8(error.message()));
        }
    });
    return 0;
}

bool Serves(std::string const& url) {
    return bern_files_served(reinterpret_cast<uint8_t const*>(url.data()), url.size()) != 0;
}

std::vector<uint8_t> ServedBytes(std::string const& url) {
    auto bytes = Take(bern_files_read(reinterpret_cast<uint8_t const*>(url.data()), url.size()));
    return {bytes.begin(), bytes.end()};
}

static BernCallbacks PrepareEngine(Catalog const& app) {
    catalog = &app;
    engine.clear();
    for (size_t i = 0; i < app.state.size(); ++i) engine.emplace_back(Value::Unit());
    bern_platform_install_with_reply(nullptr, OnPlatformRequest);
    return {nullptr, OnState, OnReply, OnSessionRequest, OnMediaRequest, OnMediaState, OnQuery};
}

static BernApp* MakeEngine(uint64_t fingerprint, std::string const& resources,
                           BernCallbacks callbacks, BernBuffer& error) {
    return bern_app_start(fingerprint, reinterpret_cast<uint8_t const*>(resources.data()),
                          resources.size(), callbacks, &error);
}

#if BERN_WITH_WINUI && BERN_PARALLEL_ENGINE
// Only the UI thread reads or writes this pointer. All callback payloads
// use the same locked Post queue as after startup, including IPC requests.
static InitialEngine* initialEngine = nullptr;

InitialEngine::InitialEngine(Catalog const& app, std::string resources) {
    if (initialEngine || handle || !window) return;
    auto callbacks = PrepareEngine(app);
    initialEngine = this;
    try {
        worker = std::thread([this, fingerprint = app.fingerprint, resources = std::move(resources), callbacks] {
            if (FAILED(RoInitialize(RO_INIT_MULTITHREADED))) return;
            invoked = true;
            result = MakeEngine(fingerprint, resources, callbacks, error);
            RoUninitialize();
        });
    } catch (std::system_error const&) {
        // A resource-starved process can still construct on the UI thread.
        initialEngine = nullptr;
    }
}

bool InitialEngine::TakeResult(BernApp*& out, BernBuffer& failure) {
    if (!worker.joinable()) return false;
    worker.join();
    if (!invoked) return false;
    // A failed factory must also be consumed exactly once, with its original
    // error. Only thread or apartment creation failure permits fallback.
    out = std::exchange(result, nullptr);
    failure = std::exchange(error, BernBuffer{});
    return true;
}

bool InitialEngine::Pending() { return initialEngine != nullptr; }

void InitialEngine::Ready() {
    if (!std::exchange(initialEngine, nullptr)) return;
    // XAML may have pumped kRun during Application::Start. Deliver only
    // after the real window, callbacks and initial snapshot are installed.
    PostMessageW(window, kRun, 0, 0);
}

InitialEngine::~InitialEngine() {
    if (worker.joinable()) worker.join();
    if (result) bern_app_stop(result);
    if (error.ptr) bern_buffer_free(error);
    if (initialEngine == this) initialEngine = nullptr;
}
#endif

std::optional<std::string> Start(Catalog const& app, std::string const& resources) {
    BernBuffer error{};
    BernApp* app_handle = nullptr;
#if BERN_WITH_WINUI && BERN_PARALLEL_ENGINE
    if (!initialEngine || !initialEngine->TakeResult(app_handle, error))
#endif
    {
        app_handle = MakeEngine(app.fingerprint, resources, PrepareEngine(app), error);
    }
    if (!app_handle) {
        auto bytes = Take(error);
        return std::string(bytes.begin(), bytes.end());
    }
    handle = app_handle;
    auto id = Take(bern_app_engine_id(handle));
    engineId.assign(id.begin(), id.end());
    ReceiveState(Take(bern_app_snapshot(handle)));
    return std::nullopt;
}

void Stop() {
    auto app = handle;
    handle = nullptr;
    if (app) bern_app_stop(app);
}

Value const& EngineValue(int field) {
    static Value const unit;
    if (field < 0 || field >= static_cast<int>(engine.size())) return unit;
    return engine[field].Get();
}

uint64_t Token(Done done, std::function<void(Failure const&)> failed) {
    auto token = nextToken++;
    replies[token] = Reply{std::move(done), std::move(failed)};
    return token;
}

void Dispatch(int command, Values const& args, Done done, std::function<void(Failure const&)> failed) {
    if (!handle || command < 0 || command >= static_cast<int>(catalog->commands.size())) return;
    auto const& spec = catalog->commands[command];
    Writer writer;
    for (size_t i = 0; i < args.size() && i < spec.params.size(); ++i) Codec::Encode(args[i], spec.params[i], catalog->types, writer);
    auto token = Token(std::move(done), std::move(failed));
    bern_app_dispatch(handle, static_cast<uint32_t>(command), writer.bytes.data(), writer.bytes.size(), token);
}

}

// ---------------------------------------------------------------------------
// Media

#pragma comment(lib, "mfplat.lib")
#pragma comment(lib, "mfuuid.lib")
#pragma comment(lib, "oleaut32.lib")
#pragma comment(lib, "shell32.lib")
#pragma comment(lib, "shlwapi.lib")

std::string PlayerState::Describe() const {
    static char const* const names[] = {"Idle", "Loading", "Ready", "Playing", "Paused", "Buffering", "Ended", "Failed", "Unavailable"};
    std::string name = phase < 9 ? names[phase] : "Unavailable";
    return name + " " + Media::Time(positionMs) + " / " + (durationMs ? Media::Time(*durationMs) : std::string("--:--"));
}

namespace Media {

static bool Started() {
    static bool const started = SUCCEEDED(MFStartup(MF_VERSION));
    return started;
}

/// The Direct3D device the media engines decode and draw with, behind one
/// DXGI device manager; null without Direct3D 11 video support, and the
/// engines then play sound only.
static IMFDXGIDeviceManager* DeviceManager() {
    static winrt::com_ptr<ID3D11Device> device;
    static winrt::com_ptr<IMFDXGIDeviceManager> manager;
    static UINT token = 0;
    if (device && device->GetDeviceRemovedReason() == S_OK) return manager.get();
    // A device the GPU lost is replaced; the engines open the new one
    // through the manager.
    winrt::com_ptr<ID3D11Device> made;
    UINT flags = D3D11_CREATE_DEVICE_VIDEO_SUPPORT | D3D11_CREATE_DEVICE_BGRA_SUPPORT;
    if (FAILED(D3D11CreateDevice(nullptr, D3D_DRIVER_TYPE_HARDWARE, nullptr, flags, nullptr, 0, D3D11_SDK_VERSION, made.put(), nullptr, nullptr)))
        return nullptr;
    // The engines use it from their own threads.
    if (auto multithread = made.try_as<ID3D11Multithread>()) multithread->SetMultithreadProtected(TRUE);
    if (!manager && FAILED(MFCreateDXGIDeviceManager(&token, manager.put()))) return nullptr;
    if (FAILED(manager->ResetDevice(made.get(), token))) return nullptr;
    device = made;
    return manager.get();
}

struct Stream;

/// Takes an engine's events, which arrive on its threads, to its stream on
/// the UI thread.
struct Notify : winrt::implements<Notify, IMFMediaEngineNotify> {
    std::weak_ptr<Stream> stream;
    uint64_t engine;
    Notify(std::weak_ptr<Stream> stream, uint64_t engine) : stream(std::move(stream)), engine(engine) {}
    HRESULT __stdcall EventNotify(DWORD event, DWORD_PTR param1, DWORD param2) noexcept override;
};

/// A view showing a player, newest last.
struct Screen {
    uint64_t token = 0;
    std::function<void(Frames const&)> changed;
    uint32_t width = 0, height = 0;
};

/// The views of each player, kept apart from its stream, which a release
/// ends while views may still show the player.
static std::unordered_map<std::string, std::vector<Screen>> screens;

/// One player of the executor. Each source gets a media engine of its own,
/// so that late events of the previous one are told apart. The engine draws
/// its frames into a swap chain of its own (windowless swap chain mode),
/// which views show; Windows tone maps HDR video there for SDR displays.
struct Stream : std::enable_shared_from_this<Stream> {
    std::string id;
    winrt::com_ptr<IMFMediaEngineEx> engine;
    /// The engine events belong to.
    uint64_t serial = 0;
    uint64_t version = 0;
    bool loaded = false, started = false, waiting = false, windowless = false, released = false;
    double volume = 1;
    bool muted = false;
    std::optional<std::string> error;
    std::chrono::steady_clock::time_point lastReport{};
    double lastPosition = 0;
    std::vector<std::function<void()>> seeks;
    Frames frames;
    /// The size the engine draws at.
    uint32_t drawnWidth = 0, drawnHeight = 0;

    explicit Stream(std::string name) : id(std::move(name)) {}

    /// A new engine with the player's volume, for a new source.
    void Start() {
        Stop();
        if (!Started()) winrt::throw_hresult(MF_E_PLATFORM_NOT_INITIALIZED);
        winrt::com_ptr<IMFMediaEngineClassFactory> factory;
        winrt::check_hresult(CoCreateInstance(CLSID_MFMediaEngineClassFactory, nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(factory.put())));
        winrt::com_ptr<IMFAttributes> attributes;
        winrt::check_hresult(MFCreateAttributes(attributes.put(), 4));
        auto notify = winrt::make_self<Notify>(weak_from_this(), serial);
        winrt::check_hresult(attributes->SetUnknown(MF_MEDIA_ENGINE_CALLBACK, static_cast<IMFMediaEngineNotify*>(notify.get())));
        if (auto manager = DeviceManager()) winrt::check_hresult(attributes->SetUnknown(MF_MEDIA_ENGINE_DXGI_MANAGER, manager));
        else bern::Report("video " + id + ": no Direct3D 11 video device, sound only");
        winrt::check_hresult(attributes->SetUINT32(MF_MEDIA_ENGINE_AUDIO_CATEGORY, AudioCategory_Media));
        winrt::check_hresult(attributes->SetGUID(MF_MEDIA_ENGINE_BROWSER_COMPATIBILITY_MODE, MF_MEDIA_ENGINE_BROWSER_COMPATIBILITY_MODE_IE_EDGE));
        winrt::com_ptr<IMFMediaEngine> made;
        winrt::check_hresult(factory->CreateInstance(0, attributes.get(), made.put()));
        engine = made.as<IMFMediaEngineEx>();
        engine->SetVolume(volume);
        engine->SetMuted(muted);
    }

    /// Shut the engine down; its later events are ignored.
    void Stop() {
        ++serial;
        windowless = false;
        drawnWidth = drawnHeight = 0;
        Present(Frames{});
        if (engine) {
            engine->Shutdown();
            engine = nullptr;
        }
    }

    /// Change what the views show.
    void Present(Frames next) {
        if (next.chain == frames.chain && next.width == frames.width && next.height == frames.height) return;
        frames = next;
        Announce();
    }

    /// Tell each view what it shows: the newest the frames, the others the
    /// size only.
    void Announce() {
        auto found = screens.find(id);
        if (found == screens.end()) return;
        std::vector<std::pair<std::function<void(Frames const&)>, Frames>> calls;
        auto const& list = found->second;
        for (size_t i = 0; i < list.size(); ++i)
            calls.emplace_back(list[i].changed, Frames{i + 1 == list.size() ? frames.chain : nullptr, frames.width, frames.height});
        for (auto& [changed, shown] : calls)
            if (changed) changed(shown);
    }

    /// Draw at the size the newest view shows the video, or at the video's
    /// own size before it has one.
    void Fit() { Fit(frames.width, frames.height); }

    void Fit(uint32_t width, uint32_t height) {
        if (!engine || !windowless) return;
        if (auto found = screens.find(id); found != screens.end() && !found->second.empty() && found->second.back().width && found->second.back().height) {
            width = found->second.back().width;
            height = found->second.back().height;
        }
        if (!width || !height || (width == drawnWidth && height == drawnHeight)) return;
        RECT target{0, 0, static_cast<LONG>(width), static_cast<LONG>(height)};
        if (SUCCEEDED(engine->UpdateVideoStream(nullptr, &target, nullptr))) {
            drawnWidth = width;
            drawnHeight = height;
        }
    }

    /// With the metadata, or a new format: have the engine draw into a
    /// swap chain and give it to the views.
    void ShowVideo() {
        DWORD width = 0, height = 0;
        // The size with the pixel aspect ratio applied.
        if (!engine || !engine->HasVideo() || FAILED(engine->GetNativeVideoSize(&width, &height)) || !width || !height) {
            Present(Frames{});
            return;
        }
        HANDLE chain = nullptr;
        if (!windowless) windowless = SUCCEEDED(engine->EnableWindowlessSwapchainMode(TRUE));
        if (windowless) {
            drawnWidth = drawnHeight = 0;
            Fit(width, height);
            // The engine owns the handle.
            if (FAILED(engine->GetVideoSwapchainHandle(&chain))) chain = nullptr;
        }
        if (!chain) bern::Report("video " + id + ": the media engine gives no swap chain, sound only");
        Present(Frames{chain, static_cast<uint32_t>(width), static_cast<uint32_t>(height)});
    }

    void Handle(DWORD event, DWORD_PTR param1, DWORD param2) {
        if (released) return;
        switch (event) {
        case MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA:
        case MF_MEDIA_ENGINE_EVENT_FORMATCHANGE:
            ShowVideo();
            Report();
            break;
        case MF_MEDIA_ENGINE_EVENT_WAITING:
        case MF_MEDIA_ENGINE_EVENT_BUFFERINGSTARTED:
            waiting = true;
            Report();
            break;
        case MF_MEDIA_ENGINE_EVENT_PLAYING:
        case MF_MEDIA_ENGINE_EVENT_BUFFERINGENDED:
            waiting = false;
            Report();
            break;
        case MF_MEDIA_ENGINE_EVENT_SEEKED: {
            Report();
            auto done = std::move(seeks);
            seeks.clear();
            for (auto& complete : done) complete();
            break;
        }
        case MF_MEDIA_ENGINE_EVENT_ERROR:
            error = Describe(static_cast<MF_MEDIA_ENGINE_ERR>(param1), static_cast<HRESULT>(param2));
            Report();
            break;
        case MF_MEDIA_ENGINE_EVENT_TIMEUPDATE: {
            // Playback reports twice a second; a jump reports at once.
            double position = engine ? engine->GetCurrentTime() : 0;
            if (std::abs(position - lastPosition) > 0.75 || std::chrono::steady_clock::now() - lastReport >= std::chrono::milliseconds(500)) Report();
            break;
        }
        case MF_MEDIA_ENGINE_EVENT_LOADEDDATA:
        case MF_MEDIA_ENGINE_EVENT_CANPLAY:
        case MF_MEDIA_ENGINE_EVENT_CANPLAYTHROUGH:
        case MF_MEDIA_ENGINE_EVENT_DURATIONCHANGE:
        case MF_MEDIA_ENGINE_EVENT_PLAY:
        case MF_MEDIA_ENGINE_EVENT_PAUSE:
        case MF_MEDIA_ENGINE_EVENT_ENDED:
        case MF_MEDIA_ENGINE_EVENT_VOLUMECHANGE:
        case MF_MEDIA_ENGINE_EVENT_STALLED:
        case MF_MEDIA_ENGINE_EVENT_EMPTIED:
            Report();
            break;
        default:
            break;
        }
    }

    /// What went wrong, as a sentence with the system's error code.
    static std::string Describe(MF_MEDIA_ENGINE_ERR code, HRESULT result) {
        std::string text;
        switch (code) {
        case MF_MEDIA_ENGINE_ERR_SRC_NOT_SUPPORTED: text = "The file is damaged or its format is not supported"; break;
        case MF_MEDIA_ENGINE_ERR_DECODE: text = "The media could not be decoded"; break;
        case MF_MEDIA_ENGINE_ERR_NETWORK: text = "The media could not be loaded from the network"; break;
        case MF_MEDIA_ENGINE_ERR_ABORTED: text = "Loading the media was aborted"; break;
        default: text = "The media could not be played"; break;
        }
        if (FAILED(result)) {
            char hex[16];
            std::snprintf(hex, sizeof hex, "0x%08X", static_cast<unsigned>(result));
            text += std::string(" (") + hex + ")";
        }
        return text;
    }

    uint32_t CurrentPhase() const {
        if (!loaded) return Phase::Idle;
        if (error) return Phase::Failed;
        if (!engine) return Phase::Loading;
        auto ready = engine->GetReadyState();
        if (ready < MF_MEDIA_ENGINE_READY_HAVE_METADATA) return started ? Phase::Buffering : Phase::Loading;
        if (engine->IsEnded()) return Phase::Ended;
        if (!engine->IsPaused()) return waiting || ready < MF_MEDIA_ENGINE_READY_HAVE_FUTURE_DATA ? Phase::Buffering : Phase::Playing;
        return started ? Phase::Paused : Phase::Ready;
    }

    void Report() {
        // Events queued before the player was released arrive afterwards.
        if (!Host::handle || released) return;
        lastReport = std::chrono::steady_clock::now();
        double position = engine ? engine->GetCurrentTime() : 0;
        lastPosition = position;
        auto phase = CurrentPhase();
        // Unknown before the metadata, infinite for live streams.
        double duration = engine ? engine->GetDuration() : std::nan("");
        bool known = std::isfinite(duration) && duration > 0;
        bool seekable = false;
        if (known) {
            winrt::com_ptr<IMFMediaTimeRange> ranges;
            seekable = SUCCEEDED(engine->GetSeekable(ranges.put())) && ranges && ranges->GetLength() > 0;
        }
        Writer w;
        w.Text(id);
        w.U64(version);
        w.U32(phase);
        w.I64((std::max)(int64_t{0}, std::llround(position * 1000)));
        if (known) {
            w.U8(1);
            w.I64(std::llround(duration * 1000));
        } else {
            w.U8(0);
        }
        w.U8(seekable ? 1 : 0);
        w.F64(std::round(volume * 1000) / 1000);
        w.U8(muted ? 1 : 0);
        if (phase == Phase::Failed && error) {
            w.U8(1);
            w.Text(*error);
        } else {
            w.U8(0);
        }
        bern_media_event(Host::handle, w.bytes.data(), w.bytes.size());
    }

    void Load(std::string const& url, uint64_t next) {
        version = next;
        started = waiting = false;
        error.reset();
        loaded = true;
        try {
            Start();
            // Local files go to the engine as paths.
            std::wstring location;
            if (auto path = Host::FilePath(url)) {
                location = *path;
            } else if (url.size() >= 5 && _strnicmp(url.c_str(), "file:", 5) == 0) {
                winrt::check_hresult(E_INVALIDARG);
            } else {
                location = std::wstring(Wide(url));
            }
            BSTR source = SysAllocString(location.c_str());
            HRESULT result = engine->SetSource(source);
            SysFreeString(source);
            winrt::check_hresult(result);
        } catch (winrt::hresult_error const& failure) {
            auto message = Utf8(failure.message());
            error = message.substr(0, message.find('\n'));
        }
        Report();
    }

    void Unload(uint64_t next) {
        version = next;
        started = waiting = loaded = false;
        error.reset();
        Stop();
        Report();
    }

    void Play() {
        started = true;
        if (engine) {
            if (engine->IsEnded()) engine->SetCurrentTime(0);
            engine->Play();
        }
        Report();
    }

    void Pause() {
        if (engine) engine->Pause();
        Report();
    }

    void SetVolume(double next) {
        volume = next;
        if (engine) engine->SetVolume(next);
        Report();
    }

    void SetMuted(bool next) {
        muted = next;
        if (engine) engine->SetMuted(next);
        Report();
    }

    void Seek(int64_t positionMs, std::function<void()> done) {
        if (!engine) {
            done();
            return;
        }
        auto shared = std::make_shared<std::function<void()>>(std::move(done));
        seeks.push_back([shared] { if (*shared) { auto f = std::move(*shared); *shared = nullptr; f(); } });
        engine->SetCurrentTime(static_cast<double>((std::max)(int64_t{0}, positionMs)) / 1000);
        // A seek that reports no completion still completes.
        std::weak_ptr<Stream> weak = shared_from_this();
        Host::After(std::chrono::seconds(3), [weak, shared] {
            if (!*shared) return;
            if (auto self = weak.lock()) self->Report();
            auto f = std::move(*shared);
            *shared = nullptr;
            f();
        });
    }

    void Release() {
        if (released) return;
        released = true;
        seeks.clear();
        Stop();
    }
};

HRESULT __stdcall Notify::EventNotify(DWORD event, DWORD_PTR param1, DWORD param2) noexcept {
    // The engine waits for this one before it settles.
    if (event == MF_MEDIA_ENGINE_EVENT_NOTIFYSTABLESTATE) {
        SetEvent(reinterpret_cast<HANDLE>(param1));
        return S_OK;
    }
    try {
        Host::Post([stream = stream, engine = engine, event, param1, param2] {
            if (auto self = stream.lock(); self && self->serial == engine) self->Handle(event, param1, param2);
        });
    } catch (...) {
    }
    return S_OK;
}

static std::unordered_map<std::string, std::shared_ptr<Stream>> streams;
static Cell<std::shared_ptr<std::map<std::string, PlayerState> const>> players{std::make_shared<std::map<std::string, PlayerState> const>()};
static uint64_t revision = 0;
static uint64_t views = 0;

static std::shared_ptr<Stream> StreamOf(std::string const& id) {
    auto& slot = streams[id];
    if (!slot) slot = std::make_shared<Stream>(id);
    return slot;
}

static std::unordered_map<uint64_t, std::string> screenPlayers;
static uint64_t nextScreen = 1;

uint64_t Show(std::string const& player, std::function<void(Frames const&)> changed) {
    auto token = nextScreen++;
    screenPlayers[token] = player;
    screens[player].push_back(Screen{token, std::move(changed)});
    auto stream = StreamOf(player);
    stream->Fit();
    stream->Announce();
    return token;
}

void Hide(uint64_t screen) {
    auto found = screenPlayers.find(screen);
    if (found == screenPlayers.end()) return;
    auto player = found->second;
    screenPlayers.erase(found);
    auto& list = screens[player];
    bool newest = !list.empty() && list.back().token == screen;
    std::erase_if(list, [screen](Screen const& s) { return s.token == screen; });
    if (list.empty()) screens.erase(player);
    if (!newest) return;
    // The next newest view shows the frames.
    if (auto stream = streams.find(player); stream != streams.end()) {
        stream->second->Fit();
        stream->second->Announce();
    }
}

void Resize(uint64_t screen, uint32_t width, uint32_t height) {
    auto found = screenPlayers.find(screen);
    if (found == screenPlayers.end()) return;
    if (auto list = screens.find(found->second); list != screens.end())
        for (auto& s : list->second)
            if (s.token == screen) {
                s.width = width;
                s.height = height;
            }
    if (auto stream = streams.find(found->second); stream != streams.end()) stream->second->Fit();
}

std::string Time(int64_t milliseconds) {
    auto seconds = (std::max)(int64_t{0}, milliseconds) / 1000;
    char text[32];
    if (seconds >= 3600)
        std::snprintf(text, sizeof text, "%lld:%02lld:%02lld", seconds / 3600, seconds % 3600 / 60, seconds % 60);
    else
        std::snprintf(text, sizeof text, "%lld:%02lld", seconds / 60, seconds % 60);
    return text;
}

static Bytes Call(BernBuffer (*function)(BernApp*, uint8_t const*, size_t), Bytes const& bytes) {
    return Host::Take(function(Host::handle, bytes.data(), bytes.size()));
}

static std::optional<Failure> StatusOf(Bytes const& reply) {
    Reader reader(reply);
    return Host::Status(reply, reader);
}

/// The application's media kernel executes the players.
static bool kernel = false;

/// `SurfaceKind::SwapChainPanel` in bern-media.
constexpr uint32_t kSwapChainPanel = 1;

bool Kernel() { return kernel; }

void AttachExecutor() {
    Writer offer;
    offer.U32(1);
    offer.U32(kSwapChainPanel);
    auto answer = Call(bern_media_kernel_attach, offer.bytes);
    try {
        Reader reader(answer);
        if (reader.U8() == 1 && reader.U32() == kSwapChainPanel) {
            kernel = true;
            ReceiveState(Host::Take(bern_media_snapshot(Host::handle)));
            return;
        }
    } catch (DecodeError const&) {
    }
    Writer w;
    w.Text("windows-mediaengine");
    w.Text("1");
    w.U8(1);  // keeps playing without a view
    w.U8(0);  // one view shows a player at a time, the newest
    if (auto failure = StatusOf(Call(bern_media_executor_attached, w.bytes))) Report("media executor: " + failure->message);
    ReceiveState(Host::Take(bern_media_snapshot(Host::handle)));
}

namespace Clock {
void Stop();
}

void DetachExecutor() {
    if (kernel) {
        // The app stops next: no frame may reach it afterwards.
        Clock::Stop();
        return;
    }
    if (Host::handle) bern_media_executor_detached(Host::handle);
    for (auto& [id, stream] : streams) stream->Release();
    streams.clear();
}

static std::optional<std::pair<std::string, PlayerState>> FromValue(Value const& value) {
    if (value.kind != Value::Kind::Record) return std::nullopt;
    auto const& fields = value.Items();
    auto field = [&](size_t index) -> Value const& {
        static Value const unit;
        return index < fields.size() ? fields[index] : unit;
    };
    PlayerState state;
    if (auto source = R::Some(field(3)); source && source->kind == Value::Kind::Record && !source->Items().empty())
        state.source = source->Items()[0].Str();
    state.phase = field(5).kind == Value::Kind::Enum ? field(5).variant : Phase::Unavailable;
    state.positionMs = field(6).i;
    if (auto duration = R::Some(field(7)); duration && duration->kind == Value::Kind::Int) state.durationMs = duration->i;
    state.seekable = R::Truthy(field(8));
    state.volume = field(9).kind == Value::Kind::Float || field(9).kind == Value::Kind::Int ? R::AsDouble(field(9)) : 1;
    state.muted = R::Truthy(field(10));
    if (auto error = R::Some(field(11)); error && error->kind == Value::Kind::Text) state.error = error->Str();
    return std::make_pair(field(0).Str(), state);
}

void ReceiveState(Bytes const& bytes) {
    try {
        Reader reader(bytes);
        auto next = reader.U64();
        auto count = reader.U32();
        if (next < revision) return;
        revision = next;
        auto states = std::make_shared<std::map<std::string, PlayerState>>();
        auto type = BType::Record("MediaPlayer");
        for (uint32_t i = 0; i < count; ++i)
            if (auto entry = FromValue(Codec::Decode(type, Host::catalog->types, reader))) (*states)[entry->first] = entry->second;
        players.Set(states);
    } catch (...) {
        ReportCurrent("media state");
    }
    if (Host::onChange) Host::onChange();
}

static void Complete(uint64_t request, std::optional<Failure> const& failure) {
    Writer w;
    w.U64(request);
    if (!failure) {
        w.U8(0);
    } else {
        w.U8(1);
        w.Text(failure->code);
        w.Text(failure->message);
    }
    if (Host::handle) bern_media_complete(Host::handle, w.bytes.data(), w.bytes.size());
}

void Request(Bytes const& bytes) {
    uint64_t request = 0, sourceVersion = 0;
    uint32_t op = 0;
    std::string player;
    Reader reader(bytes);
    try {
        request = reader.U64();
        player = reader.Text();
        sourceVersion = reader.U64();
        op = reader.U32();
        switch (op) {
        case 0:
            StreamOf(player)->Load(reader.Text(), sourceVersion);
            Complete(request, std::nullopt);
            return;
        case 1:
            StreamOf(player)->Unload(sourceVersion);
            Complete(request, std::nullopt);
            return;
        case 7:
            if (auto found = streams.find(player); found != streams.end()) {
                found->second->Release();
                streams.erase(found);
            }
            Complete(request, std::nullopt);
            return;
        }
        auto stream = StreamOf(player);
        if (stream->version != sourceVersion) {
            Complete(request, Failure{"stale_source", "a newer source is loaded"});
            return;
        }
        switch (op) {
        case 2: stream->Play(); Complete(request, std::nullopt); break;
        case 3: stream->Pause(); Complete(request, std::nullopt); break;
        case 4: stream->Seek(reader.I64(), [request] { Complete(request, std::nullopt); }); break;
        case 5: stream->SetVolume((std::clamp)(reader.F64(), 0.0, 1.0)); Complete(request, std::nullopt); break;
        case 6: stream->SetMuted(reader.U8() != 0); Complete(request, std::nullopt); break;
        default: Complete(request, Failure{"unknown_command", "unknown media operation"}); break;
        }
    } catch (DecodeError const&) {
        return;
    } catch (...) {
        ReportCurrent("media request");
        Complete(request, Failure{"media_failed", "the media backend failed"});
    }
}

static std::vector<BType> const& Parameters(MediaOp op) {
    static std::vector<std::vector<BType>> const table = {
        {},
        {BType::Text()},
        {BType::Text(), BType::Record("MediaSource")},
        {BType::Text()},
        {BType::Text()},
        {BType::Text(), BType::Int()},
        {BType::Text(), BType::Float()},
        {BType::Text(), BType::Bool()},
    };
    return table[static_cast<size_t>(op)];
}

void Send(MediaOp op, std::string const& player, Values const& args, std::function<void(Failure const&)> failed) {
    if (!Host::handle) return;
    auto const& types = Parameters(op);
    Values values{Value::Text(player)};
    values.insert(values.end(), args.begin(), args.end());
    Writer w;
    for (size_t i = 0; i < values.size() && i < types.size(); ++i) Codec::Encode(values[i], types[i], Host::catalog->types, w);
    auto token = Host::Token(nullptr, std::move(failed));
    bern_media_dispatch(Host::handle, static_cast<uint32_t>(op), w.bytes.data(), w.bytes.size(), token);
}

std::optional<Failure> Create(std::string const& player, std::string const& owner) {
    Writer w;
    w.Text(player);
    w.Text(owner);
    return StatusOf(Call(bern_media_create, w.bytes));
}

std::optional<Failure> Bind(std::string const& player, std::optional<std::string> const& url) {
    Writer w;
    w.Text(player);
    if (!url) {
        w.U8(0);
    } else {
        w.U8(1);
        w.Text(*url);
    }
    return StatusOf(Call(bern_media_bind, w.bytes));
}

void Release(std::string const& player) {
    if (!Host::handle) return;
    Writer w;
    w.Text(player);
    bern_media_release(Host::handle, w.bytes.data(), w.bytes.size());
}

std::string AttachView(std::string const& player, std::string const& window) {
    auto token = "view-" + std::to_string(++views);
    if (Host::handle) {
        Writer w;
        w.Text(token);
        w.U8(1);
        w.Text(player);
        w.Text(window);
        bern_media_view(Host::handle, w.bytes.data(), w.bytes.size());
    }
    return token;
}

void DetachView(std::string const& token) {
    if (!Host::handle) return;
    Writer w;
    w.Text(token);
    w.U8(0);
    bern_media_view(Host::handle, w.bytes.data(), w.bytes.size());
}

/// The frame clock of kernel surfaces. A thread of its own waits for each
/// vertical blank of the primary display and gives every surface a frame,
/// so the kernel keeps the display's pace while the UI thread lays out or
/// animates. A frame reaches the app with the lock held, so none arrives
/// once its surface detached or the clock stopped.
namespace Clock {

static std::mutex lock;
static std::condition_variable wake;
static std::vector<std::string> surfaces;
static BernApp* app = nullptr;
static std::thread thread;
static bool stopping = false;

static double Seconds(int64_t counter) {
    static int64_t const frequency = [] {
        LARGE_INTEGER value;
        QueryPerformanceFrequency(&value);
        return value.QuadPart;
    }();
    return static_cast<double>(counter) / static_cast<double>(frequency);
}

static double Now() {
    LARGE_INTEGER counter;
    QueryPerformanceCounter(&counter);
    return Seconds(counter.QuadPart);
}

static winrt::com_ptr<IDXGIOutput> PrimaryOutput() {
    winrt::com_ptr<IDXGIFactory1> factory;
    if (FAILED(CreateDXGIFactory1(IID_PPV_ARGS(factory.put())))) return nullptr;
    HMONITOR primary = MonitorFromPoint(POINT{0, 0}, MONITOR_DEFAULTTOPRIMARY);
    winrt::com_ptr<IDXGIOutput> fallback;
    for (UINT a = 0;; ++a) {
        winrt::com_ptr<IDXGIAdapter1> adapter;
        if (factory->EnumAdapters1(a, adapter.put()) != S_OK) break;
        for (UINT o = 0;; ++o) {
            winrt::com_ptr<IDXGIOutput> output;
            if (adapter->EnumOutputs(o, output.put()) != S_OK) break;
            if (!fallback) fallback = output;
            DXGI_OUTPUT_DESC desc{};
            if (SUCCEEDED(output->GetDesc(&desc)) && desc.Monitor == primary) return output;
        }
    }
    return fallback;
}

static void Run() {
    SetThreadDescription(GetCurrentThread(), L"Bern media frames");
    SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
    HANDLE timer = CreateWaitableTimerExW(nullptr, nullptr, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS);
    if (!timer) timer = CreateWaitableTimerW(nullptr, TRUE, nullptr);
    auto output = PrimaryOutput();
    double last = Now();
    bool boosted = false;
    int shortWaits = 0;
    for (;;) {
        {
            std::unique_lock guard(lock);
            if (!stopping && surfaces.empty() && boosted) {
                CompositorClock::Release();
                boosted = false;
            }
            wake.wait(guard, [] { return stopping || !surfaces.empty(); });
            if (stopping) {
                if (boosted) CompositorClock::Release();
                if (timer) CloseHandle(timer);
                return;
            }
            if (!boosted) {
                CompositorClock::Acquire();
                boosted = true;
            }
        }
        double period = CompositorClock::RefreshPeriod();
        double waitBegan = Now();
        bool synced = CompositorClock::Wait(80);
        if (!synced) {
            if (output && SUCCEEDED(output->WaitForVBlank())) synced = true;
            else output = nullptr;
        }
        double waited = Now() - waitBegan;
        if (synced && waited >= 0.0002) {
            shortWaits = 0;
        } else if (!synced || ++shortWaits >= 4) {
            // Fall back to high-resolution pacing only when no compositor or
            // output blank is available, or when the display is asleep and
            // blank waits return immediately several times in a row.
            double remaining = last + period - Now();
            if (remaining > 0) {
                if (timer) {
                    LARGE_INTEGER due{};
                    due.QuadPart = -static_cast<LONGLONG>(remaining * 1e7);
                    if (SetWaitableTimer(timer, &due, 0, nullptr, nullptr, FALSE))
                        WaitForSingleObject(timer, 100);
                } else {
                    Sleep((std::max)(DWORD(1), static_cast<DWORD>(remaining * 1000)));
                }
            }
        }
        double now = Now();
        last = now;
        std::lock_guard guard(lock);
        if (stopping || !app) continue;
        for (auto const& token : surfaces)
            bern_media_surface_frame(app, reinterpret_cast<uint8_t const*>(token.data()), token.size(), now, now + period);
    }
}

static void Start(std::string const& token) {
    std::lock_guard guard(lock);
    if (stopping) return;
    app = Host::handle;
    surfaces.push_back(token);
    if (!thread.joinable()) thread = std::thread(Run);
    wake.notify_all();
}

/// No frame of `token` reaches the app after this returns.
static void Stop(std::string const& token) {
    std::lock_guard guard(lock);
    std::erase(surfaces, token);
}

void Stop() {
    {
        std::lock_guard guard(lock);
        stopping = true;
        surfaces.clear();
        app = nullptr;
    }
    wake.notify_all();
    if (thread.joinable()) thread.join();
}

}

static uint32_t FitCode(uint32_t fit) { return fit <= 2 ? fit : 0; }

static void WriteSize(Writer& w, SurfaceSize size) {
    w.U32((std::max)(1u, size.width));
    w.U32((std::max)(1u, size.height));
    w.F64(size.scale > 0 && std::isfinite(size.scale) ? size.scale : 1.0);
}

std::string Attach(::IUnknown* native, SurfaceSize size, uint32_t fit, std::string const& player, std::string const& window) {
    auto token = AttachView(player, window);
    if (!Host::handle) return token;
    Writer w;
    w.Text(token);
    w.Text(player);
    w.U32(kSwapChainPanel);
    w.U64(reinterpret_cast<uint64_t>(native));
    WriteSize(w, size);
    w.U32(FitCode(fit));
    bern_media_surface_attach(Host::handle, w.bytes.data(), w.bytes.size());
    Clock::Start(token);
    return token;
}

void Resize(std::string const& token, SurfaceSize size) {
    if (!Host::handle) return;
    Writer w;
    w.Text(token);
    WriteSize(w, size);
    bern_media_surface_resize(Host::handle, w.bytes.data(), w.bytes.size());
}

void Detach(std::string const& token) {
    Clock::Stop(token);
    if (Host::handle) {
        Writer w;
        w.Text(token);
        bern_media_surface_detach(Host::handle, w.bytes.data(), w.bytes.size());
    }
    DetachView(token);
}

std::optional<PlayerState> State(std::string const& player) {
    auto const& map = *players.Get();
    auto found = map.find(player);
    if (found == map.end()) return std::nullopt;
    return found->second;
}

std::optional<PlayerState> Peek(std::string const& player) {
    auto const& map = *players.Peek();
    auto found = map.find(player);
    if (found == map.end()) return std::nullopt;
    return found->second;
}

}

// ---------------------------------------------------------------------------
// Development aids

namespace Dev {

std::optional<std::wstring> SnapshotDirectory() {
    wchar_t buffer[MAX_PATH * 2];
    auto length = GetEnvironmentVariableW(L"BERN_SNAPSHOT_DIR", buffer, MAX_PATH * 2);
    if (length == 0 || length >= MAX_PATH * 2) return std::nullopt;
    return std::wstring(buffer, length);
}

std::string Appearance() {
    wchar_t buffer[16];
    auto length = GetEnvironmentVariableW(L"BERN_APPEARANCE", buffer, 16);
    if (length == 0 || length >= 16) return {};
    return winrt::to_string(std::wstring_view(buffer, length));
}

winrt::fire_and_forget SavePng(Bytes pixels, int32_t width, int32_t height, double dpi, std::wstring path, bool dark, bool opaque) {
    using namespace winrt::Windows::Graphics::Imaging;
    using namespace winrt::Windows::Storage::Streams;
    try {
        // Off the UI thread: a window's worth of pixels takes long enough to
        // stall the interface it pictures.
        co_await winrt::resume_background();
        // The backdrop is not part of the rendering: put the content on the
        // theme's base color, as the window shows it. A capture of the
        // screen is opaque already, whatever its alpha says.
        uint8_t backdrop = dark ? 0x20 : 0xF3;
        for (size_t i = 0; i + 3 < pixels.size(); i += 4) {
            if (!opaque) {
                int rest = 255 - pixels[i + 3];
                for (int c = 0; c < 3; ++c) pixels[i + c] = static_cast<uint8_t>((std::min)(255, pixels[i + c] + backdrop * rest / 255));
            }
            pixels[i + 3] = 255;
        }
        InMemoryRandomAccessStream stream;
        auto encoder = co_await BitmapEncoder::CreateAsync(BitmapEncoder::PngEncoderId(), stream);
        encoder.SetPixelData(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Premultiplied, width, height, dpi, dpi, pixels);
        co_await encoder.FlushAsync();
        stream.Seek(0);
        Buffer buffer(static_cast<uint32_t>(stream.Size()));
        co_await stream.ReadAsync(buffer, buffer.Capacity(), InputStreamOptions::None);
        FILE* file = nullptr;
        if (_wfopen_s(&file, path.c_str(), L"wb") == 0 && file) {
            std::fwrite(buffer.data(), 1, buffer.Length(), file);
            std::fclose(file);
        }
    } catch (...) {
        ReportCurrent("snapshot");
    }
}

}

winrt::hstring ResolveFontSource(winrt::hstring const& name) {
    return Host::ResolveFontSource(name);
}

}
