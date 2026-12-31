// Bern runtime for Linux / Qt 6: QQmlEngine singleton & QQmlComponent cache
// factory, BernImageProvider (image://bern/), 23-role theme & palette engine,
// and Ctx / Parent / Region / Page / Scope lifecycle implementation.
// Generated build input; do not edit.

#include "bern_qt.h"

#include <QBuffer>
#include <QCoreApplication>
#include <QEventLoop>
#include <QImageReader>
#include <QNetworkRequest>
#include <QPixmapCache>
#include <QThread>
#include <QThreadPool>
#include <QUrlQuery>

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <mutex>
#if defined(__GLIBC__)
#include <malloc.h>
#endif

namespace bern::qt {

AppDef const* app = nullptr;

namespace Controls {
std::map<int64_t, ControlEntry> entries;
int64_t next = 1;

void Register(Ctx const& ctx, std::string_view id, std::string role, TextFn label,
    std::function<bool()> enabled, Actions actions) {
    auto token = next++;
    entries[token] = ControlEntry{
        ctx.Target(id),
        ctx.win,
        std::move(role),
        std::move(label),
        std::move(enabled),
        std::move(actions),
        ctx.shown,
    };
    Reactive::OnImmediateCleanup([token] { entries.erase(token); });
}
}  // namespace Controls

namespace B {
Cell<uint64_t> themeTick{0};
Cell<QString> globalFontFamily{};
bool hasGlobalFontFamily = false;
}  // namespace B

// ---------------------------------------------------------------------------
// Frame-sliced DeferredDispose queue & idle memory reclamation

namespace {
bool s_engineInitialized = false;
}  // namespace

namespace DeferredDispose {

namespace {

struct Task {
    std::unique_ptr<Scope> scope;
    std::vector<QPointer<QQuickItem>> items;
    size_t itemIndex = 0;
};

struct State {
    std::deque<Task> queue;
    QPointer<QTimer> timer;
    bool draining = false;
};

State& Queue() {
    static State state;
    return state;
}

void DrainSlice();

void ScheduleNextSlice() {
    auto& state = Queue();
    if (state.queue.empty() || !qApp) return;
    if (!state.timer) {
        state.timer = new QTimer(qApp);
        state.timer->setSingleShot(true);
        state.timer->setInterval(16);
        QObject::connect(state.timer, &QTimer::timeout, qApp, [] { DrainSlice(); });
    }
    if (!state.timer->isActive()) {
        state.timer->start(16);
    }
}

void DrainSlice() {
    auto& state = Queue();
    if (state.draining) return;
    state.draining = true;
    struct Guard {
        bool& flag;
        ~Guard() { flag = false; }
    } guard{state.draining};

    double const startMs = MonotonicMillis();
    size_t units = 0;
    while (!state.queue.empty()) {
        if (units > 0 && (MonotonicMillis() - startMs) >= kBudgetMs) break;
        auto& front = state.queue.front();
        if (front.scope) {
            bool done = front.scope->DisposeSome(8);
            ++units;
            if (done) {
                front.scope.reset();
            }
            continue;
        }
        size_t batch = 0;
        while (front.itemIndex < front.items.size() && batch < 8) {
            QPointer<QQuickItem> item = front.items[front.itemIndex++];
            if (item) {
                item->setParentItem(nullptr);
                item->setVisible(false);
                item->deleteLater();
            }
            ++batch;
            ++units;
        }
        if (front.itemIndex >= front.items.size()) {
            state.queue.pop_front();
        }
    }

    if (!state.queue.empty()) {
        ScheduleNextSlice();
    } else {
        MemoryTrim::ScheduleIdleTrim(250);
    }
}

}  // namespace

void Enqueue(std::unique_ptr<Scope> scope, std::vector<QPointer<QQuickItem>> items) {
    // Phase 1 (synchronous): silence effects/immediate cleanups and detach items.
    if (scope) scope->Silence();
    for (auto const& item : items) {
        if (item) {
            item->setParentItem(nullptr);
            item->setVisible(false);
        }
    }
    if (!scope && items.empty()) return;
    if (!qApp) {
        if (scope) scope->Dispose();
        for (auto const& item : items) {
            if (item) item->deleteLater();
        }
        return;
    }
    Queue().queue.push_back(Task{std::move(scope), std::move(items), 0});
    ScheduleNextSlice();
}

void EnqueueItem(QQuickItem* item) {
    if (!item) return;
    Enqueue(nullptr, {QPointer<QQuickItem>(item)});
}

void EnqueueScope(std::unique_ptr<Scope> scope) {
    if (!scope) return;
    Enqueue(std::move(scope), {});
}

void FlushAll() {
    auto& state = Queue();
    if (state.timer) state.timer->stop();
    while (!state.queue.empty()) {
        Task task = std::move(state.queue.front());
        state.queue.pop_front();
        if (task.scope) {
            task.scope->Dispose();
            task.scope.reset();
        }
        while (task.itemIndex < task.items.size()) {
            QPointer<QQuickItem> item = task.items[task.itemIndex++];
            if (item) {
                item->setParentItem(nullptr);
                item->setVisible(false);
                item->deleteLater();
            }
        }
    }
}

bool Pending() {
    return !Queue().queue.empty();
}

}  // namespace DeferredDispose

namespace MemoryTrim {

namespace {
QPointer<QTimer> s_idleTrimTimer;
}  // namespace

void TrimNow(bool aggressive) {
    if (s_engineInitialized) {
        if (auto* eng = Engine()) {
            eng->trimComponentCache();
        }
    }
    QPixmapCache::clear();
#if __has_include("bern_pictures.h")
    bern::pictures::TrimCaches(!aggressive);
#endif
    TrimAverageImageColorCache(aggressive ? 0 : 64);
    TrimIconImageCache(aggressive ? 0 : 64);
#if defined(__GLIBC__)
    malloc_trim(0);
#endif
}

void ScheduleIdleTrim(int delayMs) {
    if (!qApp) return;
    int waitMs = std::max(50, delayMs);
    if (!s_idleTrimTimer) {
        s_idleTrimTimer = new QTimer(qApp);
        s_idleTrimTimer->setSingleShot(true);
        QObject::connect(s_idleTrimTimer, &QTimer::timeout, qApp, [] {
            if (DeferredDispose::Pending()) {
                ScheduleIdleTrim(250);
                return;
            }
            TrimNow(false);
        });
    }
    s_idleTrimTimer->start(waitMs);
}

}  // namespace MemoryTrim

// ---------------------------------------------------------------------------
// Scope attachment & safe lifecycle disposal

void AttachScope(QObject* owner, std::unique_ptr<Scope> scope) {
    if (!owner || !scope) return;
    auto shared = std::shared_ptr<Scope>(std::move(scope));
    QObject::connect(owner, &QObject::destroyed, [shared]() mutable {
        if (shared) {
            shared->Dispose();
            shared.reset();
        }
    });
}

QQuickItem* WrapScope(QQuickItem* item, std::unique_ptr<Scope> scope) {
    AttachScope(item, std::move(scope));
    return item;
}

// ---------------------------------------------------------------------------
// BoundedScrollOffsets

std::optional<double> BoundedScrollOffsets::Find(std::string const& key) {
    auto found = index.find(key);
    if (found == index.end()) return std::nullopt;
    lru.splice(lru.end(), lru, found->second);
    return found->second->second;
}

void BoundedScrollOffsets::Save(std::string const& key, double offset) {
    if (key.empty() || !std::isfinite(offset)) return;
    double clamped = std::max(0.0, offset);
    if (auto found = index.find(key); found != index.end()) {
        found->second->second = clamped;
        lru.splice(lru.end(), lru, found->second);
        return;
    }
    lru.emplace_back(key, clamped);
    auto inserted = std::prev(lru.end());
    index.emplace(inserted->first, inserted);
    while (lru.size() > kMaxEntries) {
        auto oldest = lru.begin();
        index.erase(oldest->first);
        lru.pop_front();
    }
}

// ---------------------------------------------------------------------------
// Theme & 23-role palette engine

namespace {

double RelativeLuminance(QColor const& c) {
    auto lin = [](double v) {
        return v <= 0.03928 ? v / 12.92 : std::pow((v + 0.055) / 1.055, 2.4);
    };
    return 0.2126 * lin(c.redF()) + 0.7152 * lin(c.greenF()) + 0.0722 * lin(c.blueF());
}

QColor ContrastOn(QColor const& bg) {
    double lum = RelativeLuminance(bg);
    // Contrast with white vs near-black; pick higher contrast.
    double cWhite = 1.05 / (lum + 0.05);
    double cBlack = (lum + 0.05) / 0.05;
    return cWhite >= cBlack ? QColor(255, 255, 255) : QColor(18, 18, 20);
}

QColor FromRgb24(uint32_t rgb) {
    return QColor(static_cast<int>((rgb >> 16) & 0xFF),
        static_cast<int>((rgb >> 8) & 0xFF),
        static_cast<int>(rgb & 0xFF), 255);
}

QPalette const& InitialSystemPalette() {
    static QPalette initial = qApp ? QGuiApplication::palette() : QPalette();
    return initial;
}

bool PaletteLooksDark(QPalette const& pal) {
    return pal.color(QPalette::Window).lightness() < 128 &&
           pal.color(QPalette::WindowText).lightness() >= 128;
}

bool SystemIsDark() {
#if QT_VERSION >= QT_VERSION_CHECK(6, 5, 0)
    if (auto* hints = QGuiApplication::styleHints()) {
        auto scheme = hints->colorScheme();
        if (scheme == Qt::ColorScheme::Dark) return true;
        if (scheme == Qt::ColorScheme::Light) return false;
    }
#endif
    if (qApp) {
        return PaletteLooksDark(InitialSystemPalette());
    }
    return false;
}

struct PaletteCacheEntry {
    std::string rawJson;
    std::unordered_map<std::string, QColor> light;
    std::unordered_map<std::string, QColor> dark;
};

std::unordered_map<Win const*, PaletteCacheEntry>& PaletteCache() {
    static std::unordered_map<Win const*, PaletteCacheEntry> cache;
    return cache;
}

void ParsePaletteObject(QJsonObject const& obj, std::unordered_map<std::string, QColor>& out) {
    for (auto it = obj.begin(); it != obj.end(); ++it) {
        if (it.value().isString()) {
            QColor c(it.value().toString());
            if (c.isValid()) out[Utf8(it.key())] = c;
        }
    }
}

void EnsurePaletteParsed(Win const* win) {
    if (!win) return;
    auto& entry = PaletteCache()[win];
    if (entry.rawJson == win->paletteJson) return;
    entry.rawJson = win->paletteJson;
    entry.light.clear();
    entry.dark.clear();
    if (win->paletteJson.empty()) return;

    QJsonParseError err{};
    auto doc = QJsonDocument::fromJson(
        QByteArray(win->paletteJson.data(), static_cast<qsizetype>(win->paletteJson.size())), &err);
    if (err.error != QJsonParseError::NoError || !doc.isObject()) return;
    QJsonObject root = doc.object();
    // Canonical Bern runtime palette schema: `{"role": {"light": "#RRGGBB", "dark": "#RRGGBB"}}`.
    for (auto it = root.begin(); it != root.end(); ++it) {
        if (it.key() == QStringLiteral("light") || it.key() == QStringLiteral("dark")) continue;
        if (it.value().isObject()) {
            QJsonObject pair = it.value().toObject();
            std::string role = Utf8(it.key());
            if (pair.contains(QStringLiteral("light")) && pair.value(QStringLiteral("light")).isString()) {
                QColor c(pair.value(QStringLiteral("light")).toString());
                if (c.isValid()) entry.light[role] = c;
            }
            if (pair.contains(QStringLiteral("dark")) && pair.value(QStringLiteral("dark")).isString()) {
                QColor c(pair.value(QStringLiteral("dark")).toString());
                if (c.isValid()) entry.dark[role] = c;
            }
        } else if (it.value().isString()) {
            QColor c(it.value().toString());
            if (c.isValid()) {
                std::string role = Utf8(it.key());
                entry.light.try_emplace(role, c);
                entry.dark.try_emplace(role, c);
            }
        }
    }
    // Also accept mode-grouped schema: `{"light": {"role": "#..."}, "dark": {"role": "#..."}}`.
    if (root.contains(QStringLiteral("light")) && root.value(QStringLiteral("light")).isObject()) {
        ParsePaletteObject(root.value(QStringLiteral("light")).toObject(), entry.light);
    }
    if (root.contains(QStringLiteral("dark")) && root.value(QStringLiteral("dark")).isObject()) {
        ParsePaletteObject(root.value(QStringLiteral("dark")).toObject(), entry.dark);
    }
}

bool HasParsedRuntimePalette(Win const* win) {
    if (!win || win->paletteJson.empty()) return false;
    EnsurePaletteParsed(win);
    auto const& entry = PaletteCache()[win];
    return !entry.light.empty() || !entry.dark.empty();
}

bool HasParsedPaletteRole(Win const* win, bool dark, char const* role) {
    if (!win || win->paletteJson.empty() || !role) return false;
    EnsurePaletteParsed(win);
    auto const& entry = PaletteCache()[win];
    auto const& map = dark ? entry.dark : entry.light;
    return map.find(role) != map.end();
}

bool HasChoiceAccent(Win const* win, bool dark) {
    if (!win || !app || win->accentIndex < 0 ||
        static_cast<size_t>(win->accentIndex) >= app->accents.size()) {
        return false;
    }
    auto [l, d] = app->accents[static_cast<size_t>(win->accentIndex)];
    return (dark ? d : l) != 0;
}

QColor ResolveAccent(Win const* win, bool dark) {
    if (win && app && win->accentIndex >= 0 &&
        static_cast<size_t>(win->accentIndex) < app->accents.size()) {
        auto [l, d] = app->accents[static_cast<size_t>(win->accentIndex)];
        uint32_t chosen = dark ? d : l;
        if (chosen != 0) return FromRgb24(chosen);
    }
    // A parsed runtime palette `"accent"` role or an explicit accent
    // takes precedence while present. Otherwise `WindowSet(dynamic_color:)`
    // (when bound) or `[theme].dynamic_color` decides whether the desktop's
    // system accent is followed; when explicitly disabled, never fall back to
    // the desktop highlight color.
    bool dynamicDisabled = win && win->dynamicColorBound && !win->dynamicColorActive;
    bool dynamicEnabled = win && win->dynamicColorBound
        ? win->dynamicColorActive
        : (app && app->catalog.dynamicColor);
    bool follows_system = !HasParsedPaletteRole(win, dark, "accent") && dynamicEnabled;
    if (follows_system && qApp) {
        QColor sys = InitialSystemPalette().color(QPalette::Highlight);
        if (sys.isValid()) return sys;
    }
    if (app && app->catalog.brandSeed) {
        auto s = *app->catalog.brandSeed;
        QColor seed(s[0], s[1], s[2]);
        if (dark) return seed.lighter(115);
        return seed;
    }
    if (!dynamicDisabled && qApp) {
        QColor sys = InitialSystemPalette().color(QPalette::Highlight);
        if (sys.isValid()) return sys;
    }
    return dark ? QColor(0x52, 0x94, 0xE2) : QColor(0x2F, 0x6F, 0xE4);
}

QColor ResolveRole(Win const* win, bool dark, std::string_view role) {
    bool hasRuntimePalette = HasParsedRuntimePalette(win);
    if (hasRuntimePalette) {
        auto const& entry = PaletteCache()[win];
        auto const& map = dark ? entry.dark : entry.light;
        if (auto it = map.find(std::string(role)); it != map.end()) return it->second;
    }

    QPalette const& sysPal = InitialSystemPalette();
    bool sysPalDark = PaletteLooksDark(sysPal);
    bool dynamicDisabled = win && win->dynamicColorBound && !win->dynamicColorActive;
    bool dynamicEnabled = win && win->dynamicColorBound
        ? win->dynamicColorActive
        : (app && app->catalog.dynamicColor);
    // Roles not named by a runtime palette keep the platform default so partial
    // palettes (for example only overriding `accent`) do not discard desktop
    // surfaces and text colors. When `WindowSet(dynamic_color:)` is explicitly
    // disabled, fall back to neutral surfaces and never leak desktop highlight.
    bool useSysPalette = qApp && !dynamicDisabled && (sysPalDark == dark);
    QPalette pal = useSysPalette ? sysPal : QPalette();
    bool hasPaletteAccent = false;
    QColor accent;
    if (hasRuntimePalette) {
        auto const& entry = PaletteCache()[win];
        auto const& map = dark ? entry.dark : entry.light;
        if (auto it = map.find("accent"); it != map.end()) {
            accent = it->second;
            hasPaletteAccent = true;
        }
    }
    if (!accent.isValid()) accent = ResolveAccent(win, dark);
    bool followsSystemAccent = !hasPaletteAccent && dynamicEnabled;
    bool hasExplicitAccent = hasPaletteAccent || HasChoiceAccent(win, dark) ||
                             dynamicDisabled ||
                             (!followsSystemAccent && app && app->catalog.brandSeed.has_value());

    if (role == "accent") return accent;
    if (role == "on_accent") return ContrastOn(accent);
    if (role == "focus.indicator") return accent;
    if (role == "selection.background") {
        if (useSysPalette && !hasExplicitAccent) return pal.color(QPalette::Highlight);
        return accent;
    }
    if (role == "selection.foreground") {
        if (useSysPalette && !hasExplicitAccent) return pal.color(QPalette::HighlightedText);
        return ContrastOn(accent);
    }
    if (role == "selection.container" || role == "selection.container.hover") {
        QColor surface = useSysPalette ? pal.color(QPalette::Base)
                                       : (dark ? QColor(0x26, 0x29, 0x2F) : QColor(0xFF, 0xFF, 0xFF));
        double const mix = role == "selection.container" ? 0.22 : 0.30;
        return QColor(
            static_cast<int>(surface.red() * (1.0 - mix) + accent.red() * mix),
            static_cast<int>(surface.green() * (1.0 - mix) + accent.green() * mix),
            static_cast<int>(surface.blue() * (1.0 - mix) + accent.blue() * mix));
    }
    if (role == "selection.on_container") {
        return useSysPalette ? pal.color(QPalette::WindowText)
                             : (dark ? QColor(0xF2, 0xF4, 0xF8) : QColor(0x18, 0x1A, 0x1F));
    }

    if (role == "surface.canvas") {
        return useSysPalette ? pal.color(QPalette::Window)
                             : (dark ? QColor(0x1E, 0x20, 0x24) : QColor(0xF7, 0xF8, 0xFA));
    }
    if (role == "surface.panel") {
        if (useSysPalette) {
            QColor base = pal.color(QPalette::Base);
            QColor winCol = pal.color(QPalette::Window);
            return base == winCol ? (dark ? winCol.lighter(112) : winCol.darker(103)) : base;
        }
        return dark ? QColor(0x26, 0x29, 0x2F) : QColor(0xFF, 0xFF, 0xFF);
    }
    if (role == "surface.raised") {
        if (useSysPalette) {
            QColor base = pal.color(QPalette::Base);
            return dark ? base.lighter(116) : base;
        }
        return dark ? QColor(0x2E, 0x32, 0x3A) : QColor(0xFF, 0xFF, 0xFF);
    }
    if (role == "text.on_accent") {
        return ContrastOn(accent);
    }
    if (role == "text.primary" || role == "icon.primary") {
        return useSysPalette ? pal.color(QPalette::WindowText)
                             : (dark ? QColor(0xF2, 0xF4, 0xF8) : QColor(0x18, 0x1A, 0x1F));
    }
    if (role == "text.secondary" || role == "icon.secondary") {
        if (useSysPalette) {
            QColor c = pal.color(QPalette::WindowText);
            c.setAlphaF(0.68);
            return c;
        }
        return dark ? QColor(0xA6, 0xAD, 0xB8) : QColor(0x5A, 0x61, 0x6E);
    }
    if (role == "text.placeholder") {
        if (useSysPalette) {
            QColor c = pal.color(QPalette::PlaceholderText);
            if (c.isValid()) return c;
        }
        return dark ? QColor(0x7D, 0x85, 0x90) : QColor(0x7A, 0x82, 0x8E);
    }
    if (role == "status.success") {
        return dark ? QColor(0x4C, 0xC3, 0x8A) : QColor(0x1E, 0x7E, 0x4E);
    }
    if (role == "status.warning") {
        return dark ? QColor(0xF0, 0xB4, 0x44) : QColor(0xB3, 0x6B, 0x00);
    }
    if (role == "status.error") {
        return dark ? QColor(0xF2, 0x6D, 0x6D) : QColor(0xC6, 0x28, 0x28);
    }
    if (role == "control.border") {
        if (useSysPalette) {
            QColor mid = pal.color(QPalette::Mid);
            if (mid.isValid()) return mid;
        }
        return dark ? QColor(255, 255, 255, 38) : QColor(0, 0, 0, 34);
    }
    if (role == "control.track") {
        return dark ? QColor(255, 255, 255, 42) : QColor(0, 0, 0, 28);
    }
    if (role == "control.thumb") {
        return QColor(255, 255, 255);
    }
    if (role == "disabled.foreground") {
        return useSysPalette ? pal.color(QPalette::Disabled, QPalette::WindowText)
                             : (dark ? QColor(255, 255, 255, 92) : QColor(0, 0, 0, 96));
    }
    if (role == "disabled.surface") {
        return dark ? QColor(255, 255, 255, 16) : QColor(0, 0, 0, 14);
    }
    if (role == "fill.subtle") {
        return dark ? QColor(255, 255, 255, 18) : QColor(0, 0, 0, 12);
    }
    if (role == "fill.strong") {
        return dark ? QColor(255, 255, 255, 36) : QColor(0, 0, 0, 26);
    }
    // Fallback to primary text so unknown roles remain visible.
    return dark ? QColor(0xF2, 0xF4, 0xF8) : QColor(0x18, 0x1A, 0x1F);
}

}  // namespace

void UpdatePaletteCache(Win const* win) {
    EnsurePaletteParsed(win);
}

namespace B {

bool IsDark(Win const* win) {
    themeTick.Get();
    auto overrideEnv = Dev::Appearance();
    if (overrideEnv == "dark") return true;
    if (overrideEnv == "light") return false;
    if (win) {
        if (win->appearanceMode == "dark") return true;
        if (win->appearanceMode == "light") return false;
    }
    return SystemIsDark();
}

bool IsDark(Ctx const& ctx) {
    if (ctx.appearance == "dark") return true;
    if (ctx.appearance == "light") return false;
    return IsDark(ctx.win);
}

bool IsDark(QQuickItem* item) {
    themeTick.Get();
    for (QQuickItem* cur = item; cur; cur = cur->parentItem()) {
        QVariant v = cur->property("bernAppearance");
        if (v.isValid()) {
            QString mode = v.toString();
            if (mode == QStringLiteral("dark")) return true;
            if (mode == QStringLiteral("light")) return false;
        }
    }
    if (item) {
        if (auto* w = item->window()) {
            QVariant wv = w->property("bernDark");
            if (wv.isValid()) return wv.toBool();
        }
    }
    return IsDark(static_cast<Win const*>(nullptr));
}

QColor ColorOf(Win const* win, bool dark, Paint const& paint) {
    themeTick.Get();
    if (paint.fixed) {
        return FromRgb24(dark ? paint.dark : paint.light);
    }
    if (paint.role && *paint.role) {
        return ResolveRole(win, dark, paint.role);
    }
    return Qt::transparent;
}

namespace {
bool s_syncingAppPalette = false;
bool s_hasSyncedPalette = false;
QPalette s_lastSyncedPalette;
#if QT_VERSION >= QT_VERSION_CHECK(6, 5, 0)
bool s_hasSyncedColorScheme = false;
Qt::ColorScheme s_lastSyncedColorScheme = Qt::ColorScheme::Unknown;
#endif
bool s_themeTickQueued = false;

void ScheduleThemeTick() {
    if (s_themeTickQueued || !qApp) return;
    s_themeTickQueued = true;
    QMetaObject::invokeMethod(qApp, [] {
        s_themeTickQueued = false;
        B::themeTick.Set(B::themeTick.Peek() + 1);
    }, Qt::QueuedConnection);
}
}  // namespace

void SyncApplicationPalette(Win const* win, bool dark) {
    if (!qApp || s_syncingAppPalette) return;
    // Capture the unmodified system palette before we ever mutate QApplication::palette().
    (void)InitialSystemPalette();

    QColor windowBg = ResolveRole(win, dark, "surface.canvas");
    QColor panelBg = ResolveRole(win, dark, "surface.panel");
    QColor raisedBg = ResolveRole(win, dark, "surface.raised");
    QColor textFg = ResolveRole(win, dark, "text.primary");
    QColor placeholderFg = ResolveRole(win, dark, "text.placeholder");
    QColor disabledFg = ResolveRole(win, dark, "disabled.foreground");
    QColor accent = ResolveRole(win, dark, "accent");
    QColor onAccent = ResolveRole(win, dark, "text.on_accent");
    QColor border = ResolveRole(win, dark, "control.border");

    QPalette pal;
    pal.setColor(QPalette::Window, windowBg);
    pal.setColor(QPalette::WindowText, textFg);
    pal.setColor(QPalette::Base, panelBg);
    pal.setColor(QPalette::AlternateBase, raisedBg);
    pal.setColor(QPalette::ToolTipBase, raisedBg);
    pal.setColor(QPalette::ToolTipText, textFg);
    pal.setColor(QPalette::Text, textFg);
    pal.setColor(QPalette::Button, dark ? raisedBg : panelBg);
    pal.setColor(QPalette::ButtonText, textFg);
    pal.setColor(QPalette::BrightText, onAccent);
    pal.setColor(QPalette::Link, accent);
    pal.setColor(QPalette::Highlight, accent);
    pal.setColor(QPalette::HighlightedText, onAccent);
#if QT_VERSION >= QT_VERSION_CHECK(6, 6, 0)
    pal.setColor(QPalette::Accent, accent);
#endif
    pal.setColor(QPalette::PlaceholderText, placeholderFg);
    pal.setColor(QPalette::Mid, border);
    pal.setColor(QPalette::Midlight, dark ? raisedBg.lighter(110) : panelBg.darker(104));
    pal.setColor(QPalette::Dark, dark ? windowBg.darker(125) : panelBg.darker(120));
    pal.setColor(QPalette::Light, dark ? raisedBg.lighter(120) : QColor(255, 255, 255));
    pal.setColor(QPalette::Disabled, QPalette::WindowText, disabledFg);
    pal.setColor(QPalette::Disabled, QPalette::Text, disabledFg);
    pal.setColor(QPalette::Disabled, QPalette::ButtonText, disabledFg);

    static bool hasLast = false;
    static bool lastDark = false;
    static bool lastHasRuntimePalette = false;
    static bool lastDynamicActive = true;
    static QRgb lastWin = 0, lastPanel = 0, lastText = 0, lastAccent = 0;
    bool hasRuntimePalette = HasParsedRuntimePalette(win);
    bool dynamicActive = win && win->dynamicColorBound
        ? win->dynamicColorActive
        : (app && app->catalog.dynamicColor);
    bool changed = !hasLast || lastDark != dark ||
                   lastHasRuntimePalette != hasRuntimePalette ||
                   lastDynamicActive != dynamicActive ||
                   lastWin != windowBg.rgba() || lastPanel != panelBg.rgba() ||
                   lastText != textFg.rgba() || lastAccent != accent.rgba();
    if (changed) {
        hasLast = true;
        lastDark = dark;
        lastHasRuntimePalette = hasRuntimePalette;
        lastDynamicActive = dynamicActive;
        lastWin = windowBg.rgba();
        lastPanel = panelBg.rgba();
        lastText = textFg.rgba();
        lastAccent = accent.rgba();

        s_syncingAppPalette = true;
        s_hasSyncedPalette = true;
        s_lastSyncedPalette = pal;
#if QT_VERSION >= QT_VERSION_CHECK(6, 8, 0)
        if (auto* hints = QGuiApplication::styleHints()) {
            Qt::ColorScheme want = dark ? Qt::ColorScheme::Dark : Qt::ColorScheme::Light;
            s_hasSyncedColorScheme = true;
            s_lastSyncedColorScheme = want;
            if (hints->colorScheme() != want) {
                hints->setColorScheme(want);
            }
        }
#endif
        QApplication::setPalette(pal);
        s_syncingAppPalette = false;
    }
}

static void ApplyDropShadow(QQuickItem* item, std::optional<std::array<double, 3>> const& shadow) {
    if (!item) return;
    QObject* layer = item->property("layer").value<QObject*>();
    if (!layer) return;
    if (!shadow || (*shadow)[2] <= 0.001) {
        if (item->property("bernShadowManaged").toBool()) {
            layer->setProperty("enabled", false);
            layer->setProperty("effect", QVariant::fromValue<QQmlComponent*>(nullptr));
            item->setProperty("bernShadowManaged", false);
            item->setProperty("bernShadowKey", QString());
        }
        return;
    }

    static bool s_effectsUnavailable = false;
    if (s_effectsUnavailable) return;

    double const radius = std::clamp((*shadow)[0], 0.0, 64.0);
    double const offsetY = std::clamp((*shadow)[1], -64.0, 64.0);
    double const opacity = std::clamp((*shadow)[2], 0.0, 1.0);
    int const blurMax = (radius > 16.0) ? 64 : 32;
    double const blurNorm = std::clamp(radius / (static_cast<double>(blurMax) * 0.5), 0.0, 1.0);

    char keyBuf[64];
    std::snprintf(keyBuf, sizeof(keyBuf), "%.2f_%.2f_%.2f_%d", blurNorm, offsetY, opacity, blurMax);
    std::string key(keyBuf);

    if (item->property("bernShadowManaged").toBool() &&
        Utf8(item->property("bernShadowKey").toString()) == key) {
        return;
    }

    auto* eng = Engine();
    if (!eng) return;

    static std::unordered_map<std::string, QPointer<QQmlComponent>> s_shadowCache;
    QQmlComponent* comp = nullptr;
    if (auto it = s_shadowCache.find(key); it != s_shadowCache.end() && it->second) {
        comp = it->second.data();
    } else {
        QString qml = QStringLiteral(
            "import QtQuick\n"
            "import QtQuick.Effects\n"
            "Component {\n"
            "    MultiEffect {\n"
            "        property bool bernBackground: true\n"
            "        shadowEnabled: true\n"
            "        shadowColor: Qt.rgba(0, 0, 0, %1)\n"
            "        shadowBlur: %2\n"
            "        shadowHorizontalOffset: 0\n"
            "        shadowVerticalOffset: %3\n"
            "        autoPaddingEnabled: true\n"
            "        blurMax: %4\n"
            "    }\n"
            "}\n")
                          .arg(opacity, 0, 'f', 3)
                          .arg(blurNorm, 0, 'f', 3)
                          .arg(offsetY, 0, 'f', 2)
                          .arg(blurMax);
        QQmlComponent loader(eng);
        loader.setData(qml.toUtf8(), QUrl(QStringLiteral("qrc:/Bern/shadow_effect.qml")));
        if (!loader.isError() && loader.status() == QQmlComponent::Ready) {
            if (auto* created = qobject_cast<QQmlComponent*>(loader.create(eng->rootContext()))) {
                created->setParent(eng);
                s_shadowCache[key] = created;
                comp = created;
            } else {
                s_effectsUnavailable = true;
                return;
            }
        } else {
            s_effectsUnavailable = true;
            return;
        }
    }

    if (!QQmlEngine::contextForObject(item)) {
        QQmlEngine::setContextForObject(item, eng->rootContext());
    }
    layer->setProperty("smooth", true);
    layer->setProperty("effect", QVariant::fromValue<QQmlComponent*>(comp));
    layer->setProperty("enabled", true);
    item->setProperty("bernShadowManaged", true);
    item->setProperty("bernShadowKey", Wide(key));
}

static void ApplyStyleWithDark(QQuickItem* item, Win const* win, bool dark, StyleDef const* style,
    bool hovered, bool pressed, bool selected, bool focused, bool disabled) {
    if (!item || !style) return;
    Look effective = style->base;
    auto merge = [&](std::optional<Look> const& layer) {
        if (!layer) return;
        if (layer->background) effective.background = layer->background;
        if (layer->foreground) effective.foreground = layer->foreground;
        if (layer->border) effective.border = layer->border;
        if (layer->fill) effective.fill = layer->fill;
        if (layer->indicator) effective.indicator = layer->indicator;
        if (layer->borderWidth) effective.borderWidth = layer->borderWidth;
        if (layer->indicatorWidth) effective.indicatorWidth = layer->indicatorWidth;
        if (layer->indicatorEdge) effective.indicatorEdge = layer->indicatorEdge;
        if (layer->shadow) effective.shadow = layer->shadow;
        if (layer->scaleX) effective.scaleX = layer->scaleX;
        if (layer->scaleY) effective.scaleY = layer->scaleY;
        if (layer->offsetX) effective.offsetX = layer->offsetX;
        if (layer->offsetY) effective.offsetY = layer->offsetY;
        if (layer->opacity) effective.opacity = layer->opacity;
        if (layer->system) effective.system = true;
        if (layer->quiet) effective.quiet = true;
    };
    if (selected) merge(style->selected);
    if (focused) merge(style->focus);
    if (hovered) merge(style->hover);
    if (pressed) merge(style->pressed);
    if (disabled) merge(style->disabled);

    if (effective.background) {
        QColor bg = ColorOf(win, dark, *effective.background);
        item->setProperty("bernBgColor", bg);
        if (item->property("hasCustomBg").isValid()) {
            item->setProperty("hasCustomBg", true);
            item->setProperty("bgColor", bg);
        } else {
            item->setProperty("color", bg);
        }
    } else if (style->hover && style->hover->background && !item->property("hasCustomBg").isValid()) {
        QColor clear(Qt::transparent);
        item->setProperty("bernBgColor", clear);
        item->setProperty("color", clear);
    }
    if (effective.foreground) {
        QColor fg = ColorOf(win, dark, *effective.foreground);
        item->setProperty("bernFgColor", fg);
        if (item->property("hasCustomFg").isValid()) {
            item->setProperty("hasCustomFg", true);
            item->setProperty("fgColor", fg);
        }
    }
    if (effective.border) {
        QColor bc = ColorOf(win, dark, *effective.border);
        item->setProperty("bernBorderColor", bc);
        if (item->property("borderColor").isValid()) {
            item->setProperty("borderColor", bc);
        } else {
            SetQmlProp(item, "border.color", bc);
        }
    } else if (style->hover && style->hover->border) {
        QColor clear(Qt::transparent);
        item->setProperty("bernBorderColor", clear);
        if (item->property("borderColor").isValid()) {
            item->setProperty("borderColor", clear);
        } else {
            SetQmlProp(item, "border.color", clear);
        }
    }
    if (effective.borderWidth) {
        double bw = *effective.borderWidth;
        item->setProperty("bernBorderWidth", bw);
        if (item->property("borderWidth").isValid()) {
            item->setProperty("borderWidth", bw);
        } else {
            SetQmlProp(item, "border.width", bw);
        }
    } else if (effective.border) {
        if (item->property("borderWidth").isValid()) {
            item->setProperty("borderWidth", 1.0);
        } else {
            SetQmlProp(item, "border.width", 1.0);
        }
    }
    if (style->corner) {
        item->setProperty("bernRadius", *style->corner);
        if (item->property("cornerRadius").isValid()) {
            item->setProperty("cornerRadius", *style->corner);
        } else {
            item->setProperty("radius", *style->corner);
        }
    }
    if (effective.opacity) {
        item->setOpacity(*effective.opacity);
    }
    if (!item->property("bernBackground").toBool()) {
        bool const styleHasScale = style->base.scaleX || style->base.scaleY ||
            (style->hover && (style->hover->scaleX || style->hover->scaleY)) ||
            (style->pressed && (style->pressed->scaleX || style->pressed->scaleY)) ||
            (style->selected && (style->selected->scaleX || style->selected->scaleY)) ||
            (style->focus && (style->focus->scaleX || style->focus->scaleY)) ||
            (style->disabled && (style->disabled->scaleX || style->disabled->scaleY));
        if (effective.scaleX || effective.scaleY) {
            double s = effective.scaleX.value_or(effective.scaleY.value_or(1.0));
            item->setTransformOrigin(QQuickItem::Center);
            item->setScale(s);
        } else if (styleHasScale) {
            item->setScale(1.0);
        }
        ApplyDropShadow(item, effective.shadow);
    }
}

void ApplyStyle(QQuickItem* item, Win const* win, StyleDef const* style,
    bool hovered, bool pressed, bool selected, bool focused, bool disabled) {
    ApplyStyleWithDark(item, win, IsDark(win), style, hovered, pressed, selected, focused, disabled);
}

void ApplyStyle(QQuickItem* item, Ctx const& ctx, StyleDef const* style,
    bool hovered, bool pressed, bool selected, bool focused, bool disabled) {
    ApplyStyleWithDark(item, ctx.win, IsDark(ctx), style, hovered, pressed, selected, focused, disabled);
}

void ApplyShadow(QQuickItem* item, StyleDef const* style,
    bool hovered, bool pressed, bool selected, bool focused, bool disabled) {
    if (!item || !style) return;
    std::optional<std::array<double, 3>> shadow = style->base.shadow;
    if (selected && style->selected && style->selected->shadow) shadow = style->selected->shadow;
    if (focused && style->focus && style->focus->shadow) shadow = style->focus->shadow;
    if (hovered && style->hover && style->hover->shadow) shadow = style->hover->shadow;
    if (pressed && style->pressed && style->pressed->shadow) shadow = style->pressed->shadow;
    if (disabled && style->disabled && style->disabled->shadow) shadow = style->disabled->shadow;
    ApplyDropShadow(item, shadow);
}

namespace {
std::unordered_map<int64_t, bool> g_reduceMotionHolders;
int64_t g_nextReduceMotionToken = 1;
}  // namespace

bool ReducedMotion() {
    if (qEnvironmentVariable("BERN_MOTION") == QLatin1String("reduce")) return true;
    for (auto const& [_, on] : g_reduceMotionHolders) {
        if (on) return true;
    }
    return false;
}

int64_t PushReduceMotionHolder(bool active) {
    int64_t token = g_nextReduceMotionToken++;
    g_reduceMotionHolders[token] = active;
    return token;
}

void SetReduceMotionHolder(int64_t token, bool active) {
    if (auto it = g_reduceMotionHolders.find(token); it != g_reduceMotionHolders.end()) {
        it->second = active;
    }
}

void PopReduceMotionHolder(int64_t token) {
    g_reduceMotionHolders.erase(token);
}

std::optional<std::string> ResourceUrl(char const* name) {
    if (!name || !*name) return std::nullopt;
    QString base = QCoreApplication::applicationDirPath();
    QStringList candidates{
        base + QStringLiteral("/resources/") + QString::fromUtf8(name),
        base + QStringLiteral("/assets/") + QString::fromUtf8(name),
        QDir::currentPath() + QStringLiteral("/resources/") + QString::fromUtf8(name),
        QDir::currentPath() + QStringLiteral("/assets/") + QString::fromUtf8(name),
        QString::fromUtf8(name),
    };
    for (QString const& candidate : candidates) {
        if (QFileInfo::exists(candidate)) {
            return Host::FileUrl(QFileInfo(candidate).absoluteFilePath());
        }
    }
    return Host::FileUrl(base + QStringLiteral("/resources/") + QString::fromUtf8(name));
}

bool Accepts(std::string const& url, char const* kind) {
    if (!kind || !*kind || std::string_view(kind) == "any") return true;
    if (!app) return true;
    auto dot = url.rfind('.');
    if (dot == std::string::npos) return false;
    std::string ext = url.substr(dot + 1);
    auto qpos = ext.find_first_of("?#");
    if (qpos != std::string::npos) ext.resize(qpos);
    for (char& ch : ext) ch = static_cast<char>(std::tolower(static_cast<unsigned char>(ch)));
    for (auto const& [k, exts] : app->catalog.fileKinds) {
        if (k == kind) {
            for (auto const& allowed : exts) {
                if (allowed == ext) return true;
            }
            return false;
        }
    }
    return true;
}

std::function<void()> FocusOf(QQuickItem* item) {
    QPointer<QQuickItem> weak(item);
    return [weak] {
        if (weak) weak->forceActiveFocus();
    };
}

QString IconUrl(std::string_view name, QColor const& color, int sizePx) {
    QString argb = color.isValid() ? color.name(QColor::HexArgb).mid(1) : QStringLiteral("ff888888");
    QString encoded = QString::fromLatin1(QUrl::toPercentEncoding(Wide(name)));
    // Concatenate directly (never chain QString::arg(), because percent-encoded
    // bytes like `%2F` would be rewritten by subsequent `.arg()` placeholders).
    return QStringLiteral("image://bern/icon/") + encoded + QLatin1Char('/') + argb +
           QLatin1Char('/') + QString::number(std::max(8, sizePx));
}

QString ResolveImageUrl(std::string const& raw, bool dark, bool templated, QColor const& tint, double decodeMax) {
    if (raw.empty()) return {};
    QUrl url(QStringLiteral("image://bern/media"));
    QUrlQuery q;
    q.addQueryItem(QStringLiteral("src"), Wide(raw));
    q.addQueryItem(QStringLiteral("dark"), dark ? QStringLiteral("1") : QStringLiteral("0"));
    if (templated) q.addQueryItem(QStringLiteral("tpl"), QStringLiteral("1"));
    if (tint.isValid()) q.addQueryItem(QStringLiteral("tint"), tint.name(QColor::HexArgb));
    if (decodeMax > 0.0) q.addQueryItem(QStringLiteral("max"), QString::number(static_cast<int>(std::lround(decodeMax))));
    url.setQuery(q);
    return url.toString();
}

}  // namespace B

// ---------------------------------------------------------------------------
// BernImageProvider (`image://bern/`): backed by `bern_pictures.h` (disk +
// bounded memory/decoded caches, concurrency cap 4, QThreadPool decoding &
// icon rasterization, 1x physical scaling capped at 1920px, immediate cancel).

namespace {

constexpr size_t kMaxIconCacheEntries = 256;

struct IconImageLru {
    using Entry = std::pair<std::string, QImage>;
    std::mutex lock;
    std::list<Entry> lru;
    std::unordered_map<std::string, std::list<Entry>::iterator> index;
};

IconImageLru& IconCache() {
    static IconImageLru cache;
    return cache;
}

std::optional<QImage> FindCachedIcon(std::string const& key) {
    auto& cache = IconCache();
    std::lock_guard held(cache.lock);
    auto found = cache.index.find(key);
    if (found == cache.index.end()) return std::nullopt;
    cache.lru.splice(cache.lru.end(), cache.lru, found->second);
    return found->second->second;
}

void StoreCachedIcon(std::string const& key, QImage const& img) {
    if (key.empty() || img.isNull()) return;
    auto& cache = IconCache();
    std::lock_guard held(cache.lock);
    if (auto found = cache.index.find(key); found != cache.index.end()) {
        found->second->second = img;
        cache.lru.splice(cache.lru.end(), cache.lru, found->second);
        return;
    }
    cache.lru.emplace_back(key, img);
    auto inserted = std::prev(cache.lru.end());
    cache.index.emplace(key, inserted);
    while (cache.lru.size() > kMaxIconCacheEntries) {
        auto oldest = cache.lru.begin();
        cache.index.erase(oldest->first);
        cache.lru.pop_front();
    }
}

std::string MakeIconCacheKey(std::string_view name, QColor const& color, int px, QString const& theme) {
    std::string key;
    key.reserve(name.size() + 32);
    key.append(name);
    key.push_back('|');
    key.append(std::to_string(px));
    key.push_back('|');
    key.append(color.isValid() ? std::to_string(static_cast<uint32_t>(color.rgba())) : "none");
    key.push_back('|');
    key.append(Utf8(theme));
    return key;
}

QImage TintAlphaMask(QImage const& src, QColor const& color) {
    if (src.isNull() || !color.isValid()) return src;
    QImage out = src.convertToFormat(QImage::Format_ARGB32_Premultiplied);
    QPainter painter(&out);
    painter.setCompositionMode(QPainter::CompositionMode_SourceIn);
    painter.fillRect(out.rect(), color);
    painter.end();
    return out;
}

QImage RenderSvgPathData(char const* pathData, int sizePx, QColor const& color) {
    if (!pathData || !*pathData) return {};
    QString d = QString::fromUtf8(pathData).trimmed();
    // Strip optional WinUI PathIcon prefix `F1 M0,0 L20,20 Z `.
    if (d.startsWith(QStringLiteral("F1 "))) d = d.mid(3).trimmed();
    if (d.startsWith(QStringLiteral("M0,0 L20,20 Z"))) d = d.mid(13).trimmed();
    QString fill = color.isValid() ? color.name(QColor::HexRgb) : QStringLiteral("#888888");
    double opacity = color.isValid() ? color.alphaF() : 1.0;
    QString svg = QStringLiteral(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 20 20'>"
        "<path fill='%1' fill-opacity='%2' d='%3'/></svg>")
                      .arg(fill)
                      .arg(opacity, 0, 'f', 3)
                      .arg(d.toHtmlEscaped());
    QSvgRenderer renderer(svg.toUtf8());
    if (!renderer.isValid()) return {};
    int side = std::max(8, sizePx);
    QImage img(side, side, QImage::Format_ARGB32_Premultiplied);
    img.fill(Qt::transparent);
    QPainter p(&img);
    p.setRenderHint(QPainter::Antialiasing, true);
    p.setRenderHint(QPainter::SmoothPixmapTransform, true);
    renderer.render(&p);
    p.end();
    return img;
}

/// Thread-safe freedesktop icon file lookup (avoids `QPixmap` on worker threads).
QString FindThemeIconFileOnDisk(QString const& iconName, QString const& theme, QString const& fallbackTheme) {
    static std::mutex lock;
    static std::unordered_map<std::string, QString> pathCache;
    std::string key = Utf8(theme) + ":" + Utf8(fallbackTheme) + ":" + Utf8(iconName);
    {
        std::lock_guard held(lock);
        if (auto it = pathCache.find(key); it != pathCache.end()) return it->second;
    }

    QStringList themes;
    if (!theme.isEmpty()) themes << theme;
    if (!fallbackTheme.isEmpty() && !themes.contains(fallbackTheme)) themes << fallbackTheme;
    for (QString const& t : {QStringLiteral("breeze"), QStringLiteral("Adwaita"), QStringLiteral("hicolor")}) {
        if (!themes.contains(t)) themes << t;
    }

    QStringList roots;
    QString home = QDir::homePath();
    if (!home.isEmpty()) roots << (home + QStringLiteral("/.local/share/icons"));
    roots << QStringLiteral("/usr/share/icons") << QStringLiteral("/usr/local/share/icons");

    static char const* const kSubdirs[] = {
        "actions/symbolic", "actions/24", "actions/22", "actions/16", "actions/32",
        "status/symbolic", "status/24", "status/22", "status/16",
        "places/symbolic", "places/24", "places/22", "places/16",
        "devices/symbolic", "devices/24", "devices/16",
        "apps/symbolic", "apps/24", "apps/32",
        "categories/symbolic", "mimetypes/symbolic", "emblems/symbolic",
        "scalable/actions", "scalable/status", "scalable/places", "scalable/devices",
        "scalable/apps", "scalable/categories", "scalable/mimetypes", "scalable/ui",
        "symbolic/actions", "symbolic/status", "symbolic/places", "symbolic/devices",
        "symbolic/apps", "symbolic/categories", "symbolic/mimetypes", "symbolic/ui",
    };

    QString found;
    for (QString const& t : themes) {
        for (QString const& root : roots) {
            QString base = root + QLatin1Char('/') + t;
            if (!QFileInfo::exists(base)) continue;
            for (char const* sub : kSubdirs) {
                QString svgCand = base + QLatin1Char('/') + QString::fromLatin1(sub) + QLatin1Char('/') + iconName + QStringLiteral(".svg");
                if (QFileInfo::exists(svgCand)) { found = svgCand; break; }
                QString pngCand = base + QLatin1Char('/') + QString::fromLatin1(sub) + QLatin1Char('/') + iconName + QStringLiteral(".png");
                if (QFileInfo::exists(pngCand)) { found = pngCand; break; }
            }
            if (!found.isEmpty()) break;
        }
        if (!found.isEmpty()) break;
    }

    {
        std::lock_guard held(lock);
        if (pathCache.size() > 1024) pathCache.clear();
        pathCache.emplace(std::move(key), found);
    }
    return found;
}

QImage LoadThemeIconImageWorker(QString const& iconName, QString const& theme, QString const& fallbackTheme, int px, QColor const& color) {
    QString path = FindThemeIconFileOnDisk(iconName, theme, fallbackTheme);
    if (path.isEmpty()) return {};
    QImage img;
    if (path.endsWith(QStringLiteral(".svg"), Qt::CaseInsensitive)) {
        QSvgRenderer renderer(path);
        if (renderer.isValid()) {
            img = QImage(px, px, QImage::Format_ARGB32_Premultiplied);
            img.fill(Qt::transparent);
            QPainter p(&img);
            p.setRenderHint(QPainter::Antialiasing, true);
            p.setRenderHint(QPainter::SmoothPixmapTransform, true);
            renderer.render(&p);
            p.end();
        }
    } else {
        QImageReader reader(path);
        reader.setAutoTransform(true);
        QSize orig = reader.size();
        if (orig.isValid() && (orig.width() > px || orig.height() > px)) {
            reader.setScaledSize(orig.scaled(px, px, Qt::KeepAspectRatio));
        }
        img = reader.read();
    }
    if (!img.isNull() && color.isValid()) {
        img = TintAlphaMask(img, color);
    }
    return img;
}

QImage RenderIconImageImpl(std::string_view name, QColor const& color, int sizePx, QString const& theme, QString const& fallbackTheme, bool allowQIconPixmap) {
    int px = std::clamp(std::max(16, sizePx * 2), 16, 256);
    std::string cacheKey = MakeIconCacheKey(name, color, px, theme);
    if (auto cached = FindCachedIcon(cacheKey)) {
        return *cached;
    }

    std::string nameUtf8(name);
    char const* themeName = bern::IconThemeName(nameUtf8);
    char const* svgPath = bern::IconPath(nameUtf8);

    // Native freedesktop window-caption icons for frameless/unified title bars,
    // with crisp 20x20 vector fallbacks for minimal icon themes.
    if ((!themeName || !*themeName) && (!svgPath || !*svgPath)) {
        if (nameUtf8 == "window.minimize") {
            themeName = "window-minimize-symbolic";
            svgPath = "M4 10.75H16V9.25H4V10.75Z";
        } else if (nameUtf8 == "window.maximize") {
            themeName = "window-maximize-symbolic";
            svgPath = "M4.5 4.5H15.5V15.5H4.5V4.5ZM6 6V14H14V6H6Z";
        } else if (nameUtf8 == "window.restore") {
            themeName = "window-restore-symbolic";
            svgPath = "M6.5 4H16V13.5H14.5V5.5H6.5V4ZM4 6.5H13.5V16H4V6.5ZM5.5 8V14.5H12V8H5.5Z";
        } else if (nameUtf8 == "window.close") {
            themeName = "window-close-symbolic";
            svgPath = "M5.03 4.03L10 9L14.97 4.03L15.97 5.03L11 10L15.97 14.97L14.97 15.97L10 11L5.03 15.97L4.03 14.97L9 10L4.03 5.03L5.03 4.03Z";
        }
    }

    QImage iconImg;
    if ((!themeName || !*themeName) && svgPath && *svgPath) {
        iconImg = RenderSvgPathData(svgPath, px, color);
    }

    bool skipThemeForBreezeMinus = (nameUtf8 == "minus" &&
        theme.startsWith(QStringLiteral("breeze"), Qt::CaseInsensitive));
    if (iconImg.isNull() && themeName && *themeName && !skipThemeForBreezeMinus) {
        QString qName = QString::fromUtf8(themeName);
        if (allowQIconPixmap) {
            QIcon themeIcon = QIcon::fromTheme(qName);
            if (!themeIcon.isNull()) {
                QPixmap pm = themeIcon.pixmap(QSize(px, px));
                if (!pm.isNull()) {
                    iconImg = pm.toImage();
                    if (color.isValid()) iconImg = TintAlphaMask(iconImg, color);
                }
            }
        } else {
            iconImg = LoadThemeIconImageWorker(qName, theme, fallbackTheme, px, color);
        }
        if (iconImg.isNull() && svgPath && *svgPath) {
            iconImg = RenderSvgPathData(svgPath, px, color);
        }
        if (iconImg.isNull() && qName.endsWith(QStringLiteral("-symbolic"))) {
            QString stripped = qName.left(qName.size() - 9);
            if (allowQIconPixmap) {
                QIcon strippedIcon = QIcon::fromTheme(stripped);
                if (!strippedIcon.isNull()) {
                    QPixmap pm = strippedIcon.pixmap(QSize(px, px));
                    if (!pm.isNull()) {
                        iconImg = pm.toImage();
                        if (color.isValid()) iconImg = TintAlphaMask(iconImg, color);
                    }
                }
            } else {
                iconImg = LoadThemeIconImageWorker(stripped, theme, fallbackTheme, px, color);
            }
        }
    }

    if (iconImg.isNull() && svgPath && *svgPath) {
        iconImg = RenderSvgPathData(svgPath, px, color);
    }

    if (iconImg.isNull()) {
        iconImg = QImage(px, px, QImage::Format_ARGB32_Premultiplied);
        iconImg.fill(Qt::transparent);
        QPainter p(&iconImg);
        p.setRenderHint(QPainter::Antialiasing, true);
        p.setPen(QPen(color.isValid() ? color : QColor(140, 140, 140), std::max(1.5, px / 12.0)));
        p.drawEllipse(QRectF(px * 0.25, px * 0.25, px * 0.5, px * 0.5));
        p.end();
    }

    StoreCachedIcon(cacheKey, iconImg);
    return iconImg;
}

}  // namespace

void TrimIconImageCache(size_t maxEntries) {
    auto& cache = IconCache();
    std::lock_guard held(cache.lock);
    while (cache.lru.size() > maxEntries) {
        auto oldest = cache.lru.begin();
        cache.index.erase(oldest->first);
        cache.lru.pop_front();
    }
}

namespace B {

QImage RenderIconImage(std::string_view name, QColor const& color, int sizePx) {
    bool onGuiThread = qApp && QThread::currentThread() == qApp->thread();
    return RenderIconImageImpl(name, color, sizePx, QIcon::themeName(), QIcon::fallbackThemeName(), onGuiThread);
}

}  // namespace B

namespace {

std::string MakeDecodedCacheKey(std::string const& raw, QSize const& targetSize, int maxSide, bool templated, QColor const& tint) {
    std::string key;
    key.reserve(raw.size() + 48);
    key.append(raw);
    key.push_back('|');
    key.append(std::to_string(targetSize.isValid() ? targetSize.width() : 0));
    key.push_back('x');
    key.append(std::to_string(targetSize.isValid() ? targetSize.height() : 0));
    key.push_back('|');
    key.append(std::to_string(maxSide));
    key.push_back('|');
    key.push_back(templated ? '1' : '0');
    if (templated && tint.isValid()) {
        key.push_back('|');
        key.append(std::to_string(static_cast<uint32_t>(tint.rgba())));
    }
    return key;
}

class BernImageResponse : public QQuickImageResponse {
public:
    BernImageResponse(QString const& id, QSize const& requestedSize)
        : m_requestedSize(requestedSize), m_waiter(std::make_shared<bern::pictures::Waiter>()) {
        QUrl parsed(QStringLiteral("image://bern/") + id);
        QUrlQuery q(parsed);
        QString path = parsed.path();

        // 1. Icon requests: fast LRU cache hit, otherwise QThreadPool rasterization.
        if (path.startsWith(QStringLiteral("/icon")) || id.startsWith(QStringLiteral("icon"))) {
            QString name;
            QColor color;
            int sz = 0;
            if (id.startsWith(QStringLiteral("icon/"))) {
                QStringList parts = id.mid(5).split(QLatin1Char('/'));
                if (parts.size() >= 3) {
                    sz = parts.last().toInt();
                    QString argbPart = parts[parts.size() - 2];
                    if (!argbPart.isEmpty()) color = QColor(QLatin1Char('#') + argbPart);
                    name = QUrl::fromPercentEncoding(parts.mid(0, parts.size() - 2).join(QLatin1Char('/')).toUtf8());
                } else {
                    if (!parts.isEmpty()) name = QUrl::fromPercentEncoding(parts[0].toUtf8());
                    if (parts.size() >= 2 && !parts[1].isEmpty()) color = QColor(QLatin1Char('#') + parts[1]);
                }
            } else {
                name = q.queryItemValue(QStringLiteral("name"));
                color = QColor(q.queryItemValue(QStringLiteral("color")));
                sz = q.queryItemValue(QStringLiteral("size")).toInt();
            }
            if (sz <= 0) sz = requestedSize.isValid() ? std::max(requestedSize.width(), requestedSize.height()) : 20;

            std::string nameUtf8 = Utf8(name);
            QString theme = QIcon::themeName();
            QString fallbackTheme = QIcon::fallbackThemeName();
            int px = std::clamp(std::max(16, sz * 2), 16, 256);
            if (auto cached = FindCachedIcon(MakeIconCacheKey(nameUtf8, color, px, theme))) {
                m_image = std::move(*cached);
                FinishQueued();
                return;
            }

            QPointer<BernImageResponse> self(this);
            auto waiter = m_waiter;
            QThreadPool::globalInstance()->start([self, waiter, nameUtf8 = std::move(nameUtf8), color, sz, theme, fallbackTheme] {
                if (waiter->Ended()) return;
                QImage rendered = RenderIconImageImpl(nameUtf8, color, sz, theme, fallbackTheme, false);
                if (waiter->Ended()) return;
                QMetaObject::invokeMethod(qApp, [self, waiter, rendered = std::move(rendered)]() mutable {
                    if (!self || waiter->Ended() || self->m_cancelled.load(std::memory_order_acquire)) return;
                    self->m_image = std::move(rendered);
                    self->EmitFinishedOnce();
                }, Qt::QueuedConnection);
            });
            return;
        }

        // 2. Media / asset / remote image requests routed through `bern_pictures.h`.
        QString src = q.queryItemValue(QStringLiteral("src"));
        if (src.isEmpty()) src = id;
        bool templated = q.queryItemValue(QStringLiteral("tpl")) == QStringLiteral("1");
        QColor tint(q.queryItemValue(QStringLiteral("tint")));
        int requestedMax = q.queryItemValue(QStringLiteral("max")).toInt();
        int effectiveMax = (requestedMax > 0)
                               ? std::min(requestedMax, bern::pictures::kMaxDecodeSidePx)
                               : bern::pictures::kMaxDecodeSidePx;

        QSize targetSize;
        if (requestedSize.isValid() && !requestedSize.isEmpty()) {
            targetSize = QSize(
                std::min(requestedSize.width(), effectiveMax),
                std::min(requestedSize.height(), effectiveMax));
        }

        std::string raw = Utf8(src);
        std::optional<QColor> tintOpt = (templated && tint.isValid()) ? std::optional<QColor>(tint) : std::nullopt;
        std::string decodedKey = MakeDecodedCacheKey(raw, targetSize, effectiveMax, templated, tint);

        if (auto cached = bern::pictures::DecodedFind(decodedKey)) {
            m_image = std::move(*cached);
            FinishQueued();
            return;
        }

        bool isDirectScheme =
            raw.starts_with("http://") || raw.starts_with("https://") ||
            raw.starts_with("HTTP://") || raw.starts_with("HTTPS://") ||
            raw.starts_with("file:") || raw.starts_with(":/") ||
            raw.starts_with("qrc:/") || raw.starts_with("/") ||
            Host::Serves(raw);

        QPointer<BernImageResponse> self(this);
        auto waiter = m_waiter;

        if (!isDirectScheme) {
            // Relative local resource/asset name: probe & read + decode entirely on QThreadPool.
            QString appDir = QCoreApplication::applicationDirPath();
            QString cwd = QDir::currentPath();
            QThreadPool::globalInstance()->start(
                [self, waiter, src, appDir, cwd, decodedKey = std::move(decodedKey), targetSize, effectiveMax, tintOpt] {
                    if (waiter->Ended()) return;
                    QString localPath;
                    QStringList candidates{
                        src,
                        appDir + QStringLiteral("/resources/") + src,
                        appDir + QStringLiteral("/assets/") + src,
                        cwd + QStringLiteral("/resources/") + src,
                        cwd + QStringLiteral("/assets/") + src,
                    };
                    for (QString const& cand : candidates) {
                        if (QFileInfo::exists(cand)) {
                            localPath = cand;
                            break;
                        }
                    }
                    QImage decoded;
                    if (!localPath.isEmpty()) {
                        QFile file(localPath);
                        if (file.open(QIODevice::ReadOnly)) {
                            QByteArray bytes = file.readAll();
                            if (!bytes.isEmpty() && !waiter->Ended()) {
                                decoded = bern::pictures::DecodeImage(bytes, targetSize, 1.0, tintOpt, effectiveMax);
                            }
                        }
                    }
                    if (!decoded.isNull()) {
                        bern::pictures::DecodedKeep(decodedKey, decoded);
                    }
                    if (waiter->Ended()) return;
                    QMetaObject::invokeMethod(qApp, [self, waiter, decoded = std::move(decoded)]() mutable {
                        if (!self || waiter->Ended() || self->m_cancelled.load(std::memory_order_acquire)) return;
                        self->m_image = std::move(decoded);
                        self->EmitFinishedOnce();
                    }, Qt::QueuedConnection);
                });
            return;
        }

        // Route file://, qrc:/, :/, /..., engine-served, and http(s):// through `bern_pictures.h`
        // (unified 256 MiB disk cache, bounded 1 MiB byte cache, concurrency cap 4, dedup & retry).
        bern::pictures::FetchAsync(
            raw,
            waiter,
            [self, waiter, decodedKey = std::move(decodedKey), targetSize, effectiveMax, tintOpt](QByteArray const& bytes) mutable {
                if (!self || waiter->Ended() || self->m_cancelled.load(std::memory_order_acquire)) return;
                if (bytes.isEmpty()) {
                    self->EmitFinishedOnce();
                    return;
                }
                QByteArray copy = bytes;
                QThreadPool::globalInstance()->start(
                    [self, waiter, copy = std::move(copy), decodedKey = std::move(decodedKey), targetSize, effectiveMax, tintOpt] {
                        if (waiter->Ended()) return;
                        QImage decoded = bern::pictures::DecodeImage(copy, targetSize, 1.0, tintOpt, effectiveMax);
                        if (!decoded.isNull()) {
                            bern::pictures::DecodedKeep(decodedKey, decoded);
                        }
                        if (waiter->Ended()) return;
                        QMetaObject::invokeMethod(qApp, [self, waiter, decoded = std::move(decoded)]() mutable {
                            if (!self || waiter->Ended() || self->m_cancelled.load(std::memory_order_acquire)) return;
                            self->m_image = std::move(decoded);
                            self->EmitFinishedOnce();
                        }, Qt::QueuedConnection);
                    });
            });
    }

    ~BernImageResponse() override {
        m_cancelled.store(true, std::memory_order_release);
        if (m_waiter && !m_waiter->Ended()) {
            bern::pictures::Cancel(m_waiter);
        }
    }

    void cancel() override {
        m_cancelled.store(true, std::memory_order_release);
        if (m_waiter) {
            bern::pictures::Cancel(m_waiter);
        }
        EmitFinishedOnce();
    }

    QQuickTextureFactory* textureFactory() const override {
        return QQuickTextureFactory::textureFactoryForImage(m_image);
    }

    QString errorString() const override { return m_error; }

private:
    void EmitFinishedOnce() {
        if (m_finishedEmitted.exchange(true, std::memory_order_acq_rel)) return;
        emit finished();
    }

    void FinishQueued() {
        QPointer<BernImageResponse> self(this);
        QMetaObject::invokeMethod(this, [self] {
            if (self) self->EmitFinishedOnce();
        }, Qt::QueuedConnection);
    }

    QSize m_requestedSize;
    std::shared_ptr<bern::pictures::Waiter> m_waiter;
    std::atomic<bool> m_cancelled{false};
    std::atomic<bool> m_finishedEmitted{false};
    QImage m_image;
    QString m_error;
};

class BernImageProvider : public QQuickAsyncImageProvider {
public:
    BernImageProvider() = default;
    ~BernImageProvider() override = default;

    QQuickImageResponse* requestImageResponse(QString const& id, QSize const& requestedSize) override {
        return new BernImageResponse(id, requestedSize);
    }
};

}  // namespace

// ---------------------------------------------------------------------------
// QQmlEngine singleton & hashed QQmlComponent template pool

QQmlEngine* Engine() {
    static QQmlEngine* engine = [] {
        s_engineInitialized = true;
        auto* e = new QQmlEngine();
        e->addImageProvider(QStringLiteral("bern"), new BernImageProvider());
        if (qApp) {
#if QT_VERSION >= QT_VERSION_CHECK(6, 5, 0)
            if (auto* hints = QGuiApplication::styleHints()) {
                QObject::connect(hints, &QStyleHints::colorSchemeChanged, e, [](Qt::ColorScheme scheme) {
                    if (B::s_syncingAppPalette) return;
                    if (B::s_hasSyncedColorScheme && scheme == B::s_lastSyncedColorScheme) return;
                    B::ScheduleThemeTick();
                });
            }
#endif
            auto* palFilter = new BernInteractionFilter(e);
            palFilter->handler = [](QObject* obj, QEvent* ev) -> bool {
                if (obj == qApp && ev->type() == QEvent::ApplicationPaletteChange) {
                    if (B::s_syncingAppPalette) return false;
                    if (B::s_hasSyncedPalette && QApplication::palette() == B::s_lastSyncedPalette) return false;
                    B::ScheduleThemeTick();
                }
                return false;
            };
            qApp->installEventFilter(palFilter);
        }
        return e;
    }();
    return engine;
}

namespace {

uint64_t HashQmlKey(std::string_view text) {
    uint64_t h = 14695981039346656037ULL;
    for (unsigned char ch : text) {
        h ^= ch;
        h *= 1099511628211ULL;
    }
    return h;
}

struct QmlPoolEntry {
    std::string source;
    QQmlComponent* component = nullptr;
};

using QmlComponentPool = std::unordered_map<uint64_t, std::vector<QmlPoolEntry>>;

QmlComponentPool& ComponentPool() {
    static QmlComponentPool pool;
    return pool;
}

QQmlComponent* PoolFind(std::string_view key, uint64_t hash) {
    auto& pool = ComponentPool();
    auto it = pool.find(hash);
    if (it == pool.end()) return nullptr;
    for (auto const& entry : it->second) {
        if (entry.source == key) return entry.component;
    }
    return nullptr;
}

void PoolStore(std::string_view key, uint64_t hash, QQmlComponent* comp) {
    auto& bucket = ComponentPool()[hash];
    for (auto& entry : bucket) {
        if (entry.source == key) {
            entry.component = comp;
            return;
        }
    }
    bucket.push_back(QmlPoolEntry{std::string(key), comp});
}

}  // namespace

QQmlComponent* GetOrCompileQmlComponent(char const* qrcPath, char const* fallbackQml) {
    auto* eng = Engine();
    if (qrcPath && *qrcPath) {
        std::string_view key(qrcPath);
        uint64_t hash = HashQmlKey(key);
        if (auto* cached = PoolFind(key, hash)) return cached;
        auto* candidate = new QQmlComponent(eng, QUrl(QString::fromUtf8(qrcPath)), QQmlComponent::PreferSynchronous);
        if (!candidate->isError() && candidate->status() == QQmlComponent::Ready) {
            PoolStore(key, hash, candidate);
            return candidate;
        }
        delete candidate;
    }
    if (fallbackQml && *fallbackQml) {
        std::string_view key(fallbackQml);
        uint64_t hash = HashQmlKey(key) ^ 0x9e3779b97f4a7c15ULL;
        if (auto* cached = PoolFind(key, hash)) return cached;
        auto* fb = new QQmlComponent(eng);
        fb->setData(QByteArray(fallbackQml), QUrl(QStringLiteral("qrc:/Bern/inline.qml")));
        if (!fb->isError() && fb->status() == QQmlComponent::Ready) {
            PoolStore(key, hash, fb);
            return fb;
        }
        Report("qml component error: " + Utf8(fb->errorString()));
        delete fb;
    }
    return nullptr;
}

QQmlComponent* GetOrCompileQmlSource(QString const& sourceOrUrl) {
    if (sourceOrUrl.isEmpty()) return nullptr;
    std::string utf8 = Utf8(sourceOrUrl);
    uint64_t hash = HashQmlKey(utf8) ^ 0x517cc1b727220a95ULL;
    if (auto* cached = PoolFind(utf8, hash)) return cached;

    auto* eng = Engine();
    auto* comp = new QQmlComponent(eng);
    if (sourceOrUrl.startsWith(QStringLiteral("qrc:")) ||
        sourceOrUrl.startsWith(QStringLiteral("file:")) ||
        QFileInfo::exists(sourceOrUrl)) {
        QUrl url = (sourceOrUrl.startsWith(QStringLiteral("qrc:")) || sourceOrUrl.startsWith(QStringLiteral("file:")))
                       ? QUrl(sourceOrUrl)
                       : QUrl::fromLocalFile(sourceOrUrl);
        comp->loadUrl(url, QQmlComponent::PreferSynchronous);
    } else {
        comp->setData(sourceOrUrl.toUtf8(), QUrl(QStringLiteral("qrc:/Bern/native_view.qml")));
    }
    if (!comp->isError() && comp->status() == QQmlComponent::Ready) {
        PoolStore(utf8, hash, comp);
        return comp;
    }
    Report("native qml error: " + Utf8(comp->errorString()));
    delete comp;
    return nullptr;
}

QObject* CreateQmlObject(char const* qrcPath, char const* fallbackQml, QObject* parent) {
    auto* eng = Engine();
    QQmlComponent* comp = GetOrCompileQmlComponent(qrcPath, fallbackQml);
    if (!comp) return nullptr;
    QObject* obj = comp->create(eng->rootContext());
    if (!obj) {
        Report("qml create failed: " + Utf8(comp->errorString()));
        return nullptr;
    }
    QQmlEngine::setObjectOwnership(obj, QQmlEngine::CppOwnership);
    if (parent) obj->setParent(parent);
    return obj;
}

QQuickItem* CreateQmlItem(char const* qrcPath, char const* fallbackQml, QQuickItem* parent) {
    QObject* obj = CreateQmlObject(qrcPath, fallbackQml, nullptr);
    auto* item = qobject_cast<QQuickItem*>(obj);
    if (!item) {
        delete obj;
        return nullptr;
    }
    if (parent) item->setParentItem(parent);
    return item;
}

// ---------------------------------------------------------------------------
// QmlNativeBridge implementation

namespace B {

QmlNativeBridge::QmlNativeBridge(Win* win, QObject* parent) : QObject(parent), m_win(win) {}

bool QmlNativeBridge::isDark() const { return IsDark(m_win); }
QColor QmlNativeBridge::accent() const { return ColorOf(m_win, IsDark(m_win), Paint("accent")); }
QColor QmlNativeBridge::surface() const { return ColorOf(m_win, IsDark(m_win), Paint("surface.canvas")); }
QColor QmlNativeBridge::textPrimary() const { return ColorOf(m_win, IsDark(m_win), Paint("text.primary")); }
QColor QmlNativeBridge::textSecondary() const { return ColorOf(m_win, IsDark(m_win), Paint("text.secondary")); }
QColor QmlNativeBridge::border() const { return ColorOf(m_win, IsDark(m_win), Paint("control.border")); }

void QmlNativeBridge::BeginPropsBatch() {
    ++m_batchDepth;
}

void QmlNativeBridge::EndPropsBatch() {
    if (m_batchDepth <= 0) return;
    --m_batchDepth;
    if (m_batchDepth == 0 && m_propsDirty) {
        m_propsDirty = false;
        emit propsChanged();
    }
}

void QmlNativeBridge::SetProp(QString const& key, QVariant const& val) {
    auto it = m_props.constFind(key);
    if (it != m_props.constEnd() && it.value() == val) return;
    m_props.insert(key, val);
    if (m_batchDepth > 0) {
        m_propsDirty = true;
    } else {
        emit propsChanged();
    }
}

void QmlNativeBridge::SetProps(QVariantMap const& updates) {
    BeginPropsBatch();
    for (auto it = updates.constBegin(); it != updates.constEnd(); ++it) {
        SetProp(it.key(), it.value());
    }
    EndPropsBatch();
}

void QmlNativeBridge::RegisterAction(QString const& name, std::function<void(QVariant const&)> fn) {
    m_actions[Utf8(name)] = std::move(fn);
}

void QmlNativeBridge::NotifyTheme() {
    emit themeChanged();
}

QColor QmlNativeBridge::role(QString const& roleName) const {
    std::string r = Utf8(roleName);
    return ColorOf(m_win, IsDark(m_win), Paint(r.c_str()));
}

void QmlNativeBridge::invoke(QString const& actionName, QVariant const& arg) {
    if (auto it = m_actions.find(Utf8(actionName)); it != m_actions.end() && it->second) {
        it->second(arg);
    }
}

}  // namespace B

// ---------------------------------------------------------------------------
// Page implementation

Page::Page() {
    tools = new BernBoxItem(BoxMode::Row);
    tools->gap = 4.0;
    tools->crossV = Align::Center;
    leadingTools = new BernBoxItem(BoxMode::Row);
    leadingTools->gap = 4.0;
    leadingTools->crossV = Align::Center;
}

void Page::WatchShown(std::shared_ptr<ShownLink const> const& shown) {
    if (!shown) return;
    std::weak_ptr<Page> weak = shared_from_this();
    auto last = std::make_shared<bool>(IsShownPeeked(shown));
    Reactive::Run([weak, shown, last] {
        bool now = IsShownTracked(shown);
        if (*last == now) return;
        *last = now;
        if (auto self = weak.lock()) self->version.Bump();
    });
}

void Page::HideHeader(std::shared_ptr<ShownLink const> shown) {
    auto id = next++;
    hidden.emplace_back(id, shown);
    version.Bump();
    WatchShown(shown);
    Reactive::OnCleanup([self = shared_from_this(), id] {
        std::erase_if(self->hidden, [id](auto const& entry) { return entry.first == id; });
        self->version.Bump();
    });
}

BernBoxItem* Page::AddTools(bool leading) {
    auto* holder = new BernBoxItem(BoxMode::Row);
    holder->gap = inTitleBar ? 2.0 : 4.0;
    holder->crossV = Align::Center;
    QPointer<BernBoxItem> into = leading ? leadingTools : tools;
    if (into) {
        into->InsertOrdered(static_cast<int>(into->orderedChildren.size()), holder);
    }
    version.Bump();
    QPointer<BernBoxItem> weakHolder(holder);
    Reactive::OnCleanup([self = shared_from_this(), weakHolder, into] {
        if (into && weakHolder) {
            into->RemoveOrdered(weakHolder);
            weakHolder->deleteLater();
        }
        self->version.Bump();
    });
    return holder;
}

std::optional<QString> Page::Title() const {
    for (auto it = titles.rbegin(); it != titles.rend(); ++it) {
        if (IsShownPeeked(it->shown) && it->value) return it->value();
    }
    return std::nullopt;
}

std::function<void()> Page::Back() const {
    for (auto it = backs.rbegin(); it != backs.rend(); ++it) {
        if (IsShownPeeked(it->shown) && it->value) return it->value;
    }
    return nullptr;
}

QQuickItem* Page::TitleWidget() const {
    for (auto it = titleWidgets.rbegin(); it != titleWidgets.rend(); ++it) {
        if (IsShownPeeked(it->shown) && it->value) return it->value.data();
    }
    return nullptr;
}

bool Page::HeaderHidden() const {
    for (auto const& entry : hidden) {
        if (IsShownPeeked(entry.second)) return true;
    }
    return false;
}

bool Page::HasLeadingTools() const {
    if (!leadingTools) return false;
    for (auto const& child : leadingTools->orderedChildren) {
        if (auto* box = qobject_cast<BernBoxItem*>(child.data())) {
            if (box->isVisible() && !box->orderedChildren.empty()) return true;
        }
    }
    return false;
}

bool Page::HasTools() const {
    if (!tools) return false;
    for (auto const& child : tools->orderedChildren) {
        if (auto* box = qobject_cast<BernBoxItem*>(child.data())) {
            if (box->isVisible() && !box->orderedChildren.empty()) return true;
        }
    }
    return false;
}

bool Page::HasHeaderContent() const {
    return Back() || TitleWidget() || HasLeadingTools() || !Title().value_or(QString()).isEmpty();
}

// ---------------------------------------------------------------------------
// Region & Parent implementation

void Region::Elements(std::vector<QQuickItem*>& output) const {
    for (auto const& entry : items) {
        if (entry.region) {
            entry.region->Elements(output);
        } else if (entry.item) {
            output.push_back(entry.item.data());
        }
    }
}

int Region::Count() const {
    int count = 0;
    for (auto const& entry : items) {
        if (entry.region) count += entry.region->Count();
        else if (entry.item) ++count;
    }
    return count;
}

int Region::Offset() const {
    if (!up) return 0;
    int before = up->Offset();
    for (auto const& entry : up->items) {
        if (entry.region) {
            if (entry.region.get() == this) break;
            before += entry.region->Count();
        } else if (entry.item) {
            ++before;
        }
    }
    return before;
}

static std::shared_ptr<Region> RootRegionFor(QQuickItem* panel) {
    if (auto* box = qobject_cast<BernBoxItem*>(panel)) {
        if (!box->rootRegion) box->rootRegion = std::make_shared<Region>();
        return box->rootRegion;
    }
    return std::make_shared<Region>();
}

Parent Parent::Of(QQuickItem* panel) {
    Parent p;
    p.container = panel;
    p.region = RootRegionFor(panel);
    p.root = p.region;
    return p;
}

Parent Parent::Window(QQuickItem* panel) {
    Parent p = Of(panel);
    p.window = true;
    return p;
}

Parent Parent::OfList(QQuickItem* panel) {
    Parent p = Of(panel);
    p.isList = true;
    return p;
}

Parent Parent::Aligned(QQuickItem* panel, std::optional<Align> h, std::optional<Align> v) {
    Parent p = Of(panel);
    p.crossH = h;
    p.crossV = v;
    return p;
}

Parent Parent::Wrap(QQuickItem* panel) const {
    Parent child = Of(panel);
    child.isList = isList;
    child.flow = flow;
    child.window = window;
    child.fillRows = fillRows;
    return child;
}

bool Parent::IsHorizontal() const {
    if (auto* box = qobject_cast<BernBoxItem*>(container.data())) {
        return box->mode == BoxMode::Row;
    }
    return false;
}

void Parent::Add(QQuickItem* item) const {
    if (!item || !region) return;
    if (crossH) item->setProperty("bernAlignH", static_cast<int>(*crossH));
    if (crossV) item->setProperty("bernAlignV", static_cast<int>(*crossV));
    if (fillRows) item->setProperty("bernFillW", true);

    int index = region->Offset() + region->Count();
    region->items.push_back(Region::Entry{QPointer<QQuickItem>(item), nullptr});

    if (insertFn) {
        insertFn(index, item);
    } else if (auto* box = qobject_cast<BernBoxItem*>(container.data())) {
        box->InsertOrdered(index, item);
    } else if (container) {
        item->setParentItem(container);
    }
}

Parent Parent::Sub() const {
    auto child = std::make_shared<Region>();
    child->up = region.get();
    region->items.push_back(Region::Entry{nullptr, child});
    Parent sub = *this;
    sub.region = child;
    return sub;
}

void Parent::Detach(QQuickItem* item) const {
    if (!item) return;
    if (removeFn) {
        removeFn(item);
    } else if (auto* box = qobject_cast<BernBoxItem*>(container.data())) {
        box->RemoveOrdered(item);
    } else {
        item->setParentItem(nullptr);
    }
    item->setVisible(false);
    item->deleteLater();
}

void Parent::Clear(bool immediate) const {
    if (!region) return;
    std::vector<QQuickItem*> elements;
    region->Elements(elements);
    region->items.clear();
    if (!immediate && elements.size() > 8) {
        std::vector<QPointer<QQuickItem>> deferred;
        deferred.reserve(elements.size());
        for (QQuickItem* el : elements) {
            if (!el) continue;
            if (removeFn) {
                removeFn(el);
            } else if (auto* box = qobject_cast<BernBoxItem*>(container.data())) {
                box->RemoveOrdered(el);
            } else {
                el->setParentItem(nullptr);
            }
            el->setVisible(false);
            deferred.emplace_back(el);
        }
        DeferredDispose::Enqueue(nullptr, std::move(deferred));
        return;
    }
    for (QQuickItem* el : elements) {
        Detach(el);
    }
}

void Parent::Reorder(std::vector<Parent> const& order) const {
    if (!region) return;
    std::vector<QQuickItem*> existing;
    region->Elements(existing);
    if (auto* box = qobject_cast<BernBoxItem*>(container.data())) {
        for (QQuickItem* el : existing) box->RemoveOrdered(el);
    }
    region->items.clear();
    for (auto const& child : order) {
        if (child.region) {
            child.region->up = region.get();
            region->items.push_back(Region::Entry{nullptr, child.region});
        }
    }
    int start = region->Offset();
    std::vector<QQuickItem*> updated;
    region->Elements(updated);
    for (int i = 0; i < static_cast<int>(updated.size()); ++i) {
        if (insertFn) insertFn(start + i, updated[static_cast<size_t>(i)]);
        else if (auto* box = qobject_cast<BernBoxItem*>(container.data())) {
            box->InsertOrdered(start + i, updated[static_cast<size_t>(i)]);
        }
    }
}

void Parent::Remove(Parent const& child) const {
    child.Clear(true);
    if (!region || !child.region) return;
    std::erase_if(region->items, [&](Region::Entry const& e) {
        return e.region.get() == child.region.get();
    });
}

// ---------------------------------------------------------------------------
// Ctx helpers & Dispatch

Value Ctx::Session(int session, int field) const {
    return win ? win->CellOf(Field{session, field}).Get() : Value::Unit();
}

Value Ctx::WindowFlag(std::string_view name) const {
    if (name == "key") return Value::Text(win ? win->key : std::string());
    if (!win) return Value::Bool(false);
    if (name == "fullscreen") return Value::Bool(win->fullscreen.Get());
    if (name == "touch") return Value::Bool(win->touch.Get());
    if (name == "idle") return Value::Bool(win->idle.Get());
    if (name == "hovered") return Value::Bool(win->attachedHost ? win->attachedHost->hovered.Get() : win->hovered.Get());
    if (name == "short") return Value::Bool(win->isShort.Get());
    if (name == "tv" || name == "low_ram") return Value::Bool(false);
    if (name == "keyboard" || name == "menu_bar") return Value::Bool(true);
    return Value::Bool(win->size.Get() == name);
}

Value Ctx::Player(std::string_view player, std::string_view field) const {
    auto state = Media::State(std::string(player)).value_or(PlayerState{});
    double position = static_cast<double>(state.positionMs) / 1000.0;
    double duration = state.durationMs ? static_cast<double>(*state.durationMs) / 1000.0 : 0.0;
    if (field == "position") return Value::Float(position);
    if (field == "duration") return Value::Float(duration);
    if (field == "progress") return Value::Float(duration > 0 ? std::clamp(position / duration, 0.0, 1.0) : 0.0);
    if (field == "position_ms") return Value::Int(state.positionMs);
    if (field == "duration_ms") return state.durationMs ? Value::Some(Value::Int(*state.durationMs)) : Value::None();
    if (field == "playing") return Value::Bool(state.Is(Phase::Playing));
    if (field == "paused") return Value::Bool(state.Is(Phase::Paused));
    if (field == "buffering") return Value::Bool(state.Is(Phase::Loading) || state.Is(Phase::Buffering));
    if (field == "ended") return Value::Bool(state.Is(Phase::Ended));
    if (field == "failed") return Value::Bool(state.Is(Phase::Failed));
    if (field == "seekable") return Value::Bool(state.seekable);
    if (field == "volume") return Value::Float(state.volume);
    if (field == "muted") return Value::Bool(state.muted);
    return Value::Unit();
}

Value Ctx::Read(Field field) const { return win ? win->CellOf(field).Get() : Value::Unit(); }
Value Ctx::Peek(Field field) const { return win ? win->CellOf(field).Peek() : Value::Unit(); }
bool Ctx::Write(Field field, Value const& value) const { return win ? win->Write(field, value) : false; }

std::function<void(Failure const&)> ShowIn(Ctx const& ctx) {
    auto* win = ctx.win;
    std::weak_ptr<bool> alive = win ? std::weak_ptr<bool>(win->life) : std::weak_ptr<bool>();
    return [win, alive](Failure const& failure) {
        if (!alive.expired() && win) win->Fail(failure);
    };
}

void Dispatch(Ctx const& ctx, int command, Values const& args, Done done) {
    Host::Dispatch(command, args, std::move(done), ShowIn(ctx));
}

}  // namespace bern::qt
