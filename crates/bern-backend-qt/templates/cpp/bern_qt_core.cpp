// Bern runtime for Linux / Qt 6: QQmlEngine singleton & QQmlComponent cache
// factory, BernImageProvider (image://bern/), 23-role theme & palette engine,
// and Ctx / Parent / Region / Page / Scope lifecycle implementation.
// Generated build input; do not edit.

#include "bern_qt.h"

#include <QBuffer>
#include <QCoreApplication>
#include <QEventLoop>
#include <QNetworkRequest>
#include <QThreadPool>
#include <QUrlQuery>

#include <algorithm>
#include <cmath>
#include <mutex>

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
    Reactive::OnCleanup([token] { entries.erase(token); });
}
}  // namespace Controls

namespace B {
Cell<uint64_t> themeTick{0};
Cell<QString> globalFontFamily{};
bool hasGlobalFontFamily = false;
}  // namespace B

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

QColor ResolveAccent(Win const* win, bool dark) {
    if (win && app && win->accentIndex >= 0 &&
        static_cast<size_t>(win->accentIndex) < app->accents.size()) {
        auto [l, d] = app->accents[static_cast<size_t>(win->accentIndex)];
        uint32_t chosen = dark ? d : l;
        if (chosen != 0) return FromRgb24(chosen);
    }
    if (app && app->catalog.brandSeed) {
        auto s = *app->catalog.brandSeed;
        QColor seed(s[0], s[1], s[2]);
        if (dark) return seed.lighter(115);
        return seed;
    }
    if (qApp) {
        QColor sys = QGuiApplication::palette().color(QPalette::Highlight);
        if (sys.isValid()) return sys;
    }
    return dark ? QColor(0x52, 0x94, 0xE2) : QColor(0x2F, 0x6F, 0xE4);
}

QColor ResolveRole(Win const* win, bool dark, std::string_view role) {
    if (win && !win->paletteJson.empty()) {
        EnsurePaletteParsed(win);
        auto const& entry = PaletteCache()[win];
        auto const& map = dark ? entry.dark : entry.light;
        if (auto it = map.find(std::string(role)); it != map.end()) return it->second;
    }

    QPalette const& sysPal = InitialSystemPalette();
    bool sysPalDark = PaletteLooksDark(sysPal);
    bool useSysPalette = qApp && (sysPalDark == dark);
    QPalette pal = useSysPalette ? sysPal : QPalette();
    QColor accent;
    if (win && !win->paletteJson.empty()) {
        auto const& entry = PaletteCache()[win];
        auto const& map = dark ? entry.dark : entry.light;
        if (auto it = map.find("accent"); it != map.end()) accent = it->second;
    }
    if (!accent.isValid()) accent = ResolveAccent(win, dark);

    if (role == "accent") return accent;
    if (role == "on_accent") return ContrastOn(accent);
    if (role == "focus.indicator") return accent;
    if (role == "selection.background") {
        if (useSysPalette) return pal.color(QPalette::Highlight);
        return accent;
    }
    if (role == "selection.foreground") {
        if (useSysPalette) return pal.color(QPalette::HighlightedText);
        return ContrastOn(accent);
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

bool IsDark(QQuickItem* item) {
    themeTick.Get();
    if (item) {
        QVariant v = item->property("bernAppearance");
        if (v.isValid()) {
            QString mode = v.toString();
            if (mode == QStringLiteral("dark")) return true;
            if (mode == QStringLiteral("light")) return false;
        }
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
    static QRgb lastWin = 0, lastPanel = 0, lastText = 0, lastAccent = 0;
    bool changed = !hasLast || lastDark != dark ||
                   lastWin != windowBg.rgba() || lastPanel != panelBg.rgba() ||
                   lastText != textFg.rgba() || lastAccent != accent.rgba();
    if (changed) {
        hasLast = true;
        lastDark = dark;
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

void ApplyStyle(QQuickItem* item, Win const* win, StyleDef const* style,
    bool hovered, bool pressed, bool selected, bool focused, bool disabled) {
    if (!item || !style) return;
    bool dark = IsDark(win);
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
    if (effective.scaleX || effective.scaleY) {
        double s = effective.scaleX.value_or(effective.scaleY.value_or(1.0));
        item->setScale(s);
    }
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
// BernImageProvider (`image://bern/`): icons, resources, served URLs, HTTP(S),
// SVG rasterization, HDR tone-mapping, and animated WebP first-frame decode.

namespace {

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

}  // namespace

namespace B {

QImage RenderIconImage(std::string_view name, QColor const& color, int sizePx) {
    int px = std::max(16, sizePx * 2);  // HiDPI crispness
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
    // Application-bundled .svg icons (no freedesktop mapping) render directly via SVG path.
    if ((!themeName || !*themeName) && svgPath && *svgPath) {
        iconImg = RenderSvgPathData(svgPath, px, color);
    }

    // Standard Bern symbols: try exact symbolic theme icon first.
    // Note: KDE Breeze's `list-remove-symbolic` draws a cross (`×`) instead of a minus bar,
    // so prefer the built-in vector minus outline when Breeze is active.
    bool skipThemeForBreezeMinus = (nameUtf8 == "minus" &&
        QIcon::themeName().startsWith(QStringLiteral("breeze"), Qt::CaseInsensitive));
    if (iconImg.isNull() && themeName && *themeName && !skipThemeForBreezeMinus) {
        QString qName = QString::fromUtf8(themeName);
        QIcon themeIcon = QIcon::fromTheme(qName);
        if (!themeIcon.isNull()) {
            QPixmap pm = themeIcon.pixmap(QSize(px, px));
            if (!pm.isNull()) {
                iconImg = pm.toImage();
                if (color.isValid()) iconImg = TintAlphaMask(iconImg, color);
            }
        }
        // Prefer crisp built-in vector fallback over stripping `-symbolic`
        // (avoids non-symbolic icon-theme mismatches like `list-remove` rendering as `×`).
        if (iconImg.isNull() && svgPath && *svgPath) {
            iconImg = RenderSvgPathData(svgPath, px, color);
        }
        if (iconImg.isNull() && qName.endsWith(QStringLiteral("-symbolic"))) {
            QString stripped = qName.left(qName.size() - 9);
            QIcon strippedIcon = QIcon::fromTheme(stripped);
            if (!strippedIcon.isNull()) {
                QPixmap pm = strippedIcon.pixmap(QSize(px, px));
                if (!pm.isNull()) {
                    iconImg = pm.toImage();
                    if (color.isValid()) iconImg = TintAlphaMask(iconImg, color);
                }
            }
        }
    }

    if (iconImg.isNull() && svgPath && *svgPath) {
        iconImg = RenderSvgPathData(svgPath, px, color);
    }

    if (iconImg.isNull()) {
        // Minimal neutral glyph fallback when neither system theme nor SVG path supplies it.
        iconImg = QImage(px, px, QImage::Format_ARGB32_Premultiplied);
        iconImg.fill(Qt::transparent);
        QPainter p(&iconImg);
        p.setRenderHint(QPainter::Antialiasing, true);
        p.setPen(QPen(color.isValid() ? color : QColor(140, 140, 140), std::max(1.5, px / 12.0)));
        p.drawEllipse(QRectF(px * 0.25, px * 0.25, px * 0.5, px * 0.5));
        p.end();
    }
    return iconImg;
}

}  // namespace B

namespace {

QImage DecodeBytesToImage(QByteArray const& data, QSize const& requestedSize, int maxSide, bool templated, QColor const& tint) {
    if (data.isEmpty()) return {};
    auto const* bytes = reinterpret_cast<uint8_t const*>(data.constData());
    size_t len = static_cast<size_t>(data.size());

    QImage img;

    // 1. SVG detection
    QByteArray head = data.left(256).trimmed();
    if (head.startsWith("<svg") || head.contains("<svg")) {
        QSvgRenderer renderer(data);
        if (renderer.isValid()) {
            QSize target = requestedSize.isValid() ? requestedSize : renderer.defaultSize();
            if (!target.isValid() || target.isEmpty()) target = QSize(64, 64);
            if (maxSide > 0 && (target.width() > maxSide || target.height() > maxSide)) {
                target.scale(maxSide, maxSide, Qt::KeepAspectRatio);
            }
            img = QImage(target, QImage::Format_ARGB32_Premultiplied);
            img.fill(Qt::transparent);
            QPainter p(&img);
            p.setRenderHint(QPainter::Antialiasing, true);
            renderer.render(&p);
            p.end();
        }
    }

    // 2. HDR picture decode via Rust (`bern_picture_decode`)
    if (img.isNull() && bern_picture_kind(bytes, len) != 0) {
        BernPicture pic{};
        if (bern_picture_decode(bytes, len, 1.0f, &pic) && pic.pixels && pic.width > 0 && pic.height > 0) {
            img = QImage(static_cast<int>(pic.width), static_cast<int>(pic.height), QImage::Format_RGBA8888);
            auto toSrgb = [](float v) -> uint8_t {
                float mapped = v <= 0.0f ? 0.0f : (v / (1.0f + v * 0.25f));
                mapped = std::clamp(mapped, 0.0f, 1.0f);
                float gamma = mapped <= 0.0031308f ? mapped * 12.92f : 1.055f * std::pow(mapped, 1.0f / 2.4f) - 0.055f;
                return static_cast<uint8_t>(std::lround(std::clamp(gamma, 0.0f, 1.0f) * 255.0f));
            };
            for (uint32_t y = 0; y < pic.height; ++y) {
                uint8_t* dst = img.scanLine(static_cast<int>(y));
                float const* src = pic.pixels + static_cast<size_t>(y) * pic.width * 4;
                for (uint32_t x = 0; x < pic.width; ++x) {
                    dst[x * 4 + 0] = toSrgb(src[x * 4 + 0]);
                    dst[x * 4 + 1] = toSrgb(src[x * 4 + 1]);
                    dst[x * 4 + 2] = toSrgb(src[x * 4 + 2]);
                    dst[x * 4 + 3] = static_cast<uint8_t>(std::lround(std::clamp(src[x * 4 + 3], 0.0f, 1.0f) * 255.0f));
                }
            }
            bern_picture_free(pic);
        }
    }

    // 3. Animated WebP decode via Rust (`bern_animated_webp_decode`)
    if (img.isNull() && bern_animated_webp_is(bytes, len)) {
        BernAnimatedPicture anim{};
        uint32_t cap = maxSide > 0 ? static_cast<uint32_t>(maxSide) : 0u;
        if (bern_animated_webp_decode(bytes, len, cap, &anim) && anim.pixels && anim.width > 0 && anim.height > 0) {
            size_t frameBytes = static_cast<size_t>(anim.width) * anim.height * 4;
            if (anim.pixels_len >= frameBytes) {
                QImage view(anim.pixels, static_cast<int>(anim.width), static_cast<int>(anim.height),
                    static_cast<int>(anim.width * 4), QImage::Format_ARGB32_Premultiplied);
                img = view.copy();
            }
            bern_animated_webp_free(anim);
        }
    }

    // 4. Standard QImage decode
    if (img.isNull()) {
        img.loadFromData(data);
    }

    if (!img.isNull()) {
        if (maxSide > 0 && (img.width() > maxSide || img.height() > maxSide)) {
            img = img.scaled(maxSide, maxSide, Qt::KeepAspectRatio, Qt::SmoothTransformation);
        }
        if (requestedSize.isValid() && !requestedSize.isEmpty() &&
            (img.width() > requestedSize.width() * 2 || img.height() > requestedSize.height() * 2)) {
            img = img.scaled(requestedSize, Qt::KeepAspectRatio, Qt::SmoothTransformation);
        }
        if (templated && tint.isValid()) {
            img = TintAlphaMask(img, tint);
        }
    }
    return img;
}

class BernImageResponse : public QQuickImageResponse {
public:
    BernImageResponse(QString const& id, QSize const& requestedSize, QNetworkAccessManager* nam)
        : m_requestedSize(requestedSize) {
        QUrl parsed(QStringLiteral("image://bern/") + id);
        QUrlQuery q(parsed);
        QString path = parsed.path();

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
            m_image = B::RenderIconImage(Utf8(name), color, sz);
            QMetaObject::invokeMethod(this, [this] { emit finished(); }, Qt::QueuedConnection);
            return;
        }

        QString src = q.queryItemValue(QStringLiteral("src"));
        if (src.isEmpty()) src = id;
        bool templated = q.queryItemValue(QStringLiteral("tpl")) == QStringLiteral("1");
        QColor tint(q.queryItemValue(QStringLiteral("tint")));
        int maxSide = q.queryItemValue(QStringLiteral("max")).toInt();
        std::string raw = Utf8(src);

        // 1. Engine-served custom scheme (`bern_files_served` / `bern_files_read`)
        if (Host::Serves(raw)) {
            QPointer<BernImageResponse> self(this);
            QThreadPool::globalInstance()->start([self, raw, requestedSize, maxSide, templated, tint] {
                auto vec = Host::ServedBytes(raw);
                QImage decoded;
                if (!vec.empty()) {
                    QByteArray ba(reinterpret_cast<char const*>(vec.data()), static_cast<qsizetype>(vec.size()));
                    decoded = DecodeBytesToImage(ba, requestedSize, maxSide, templated, tint);
                }
                QMetaObject::invokeMethod(qApp, [self, decoded = std::move(decoded)]() mutable {
                    if (!self) return;
                    self->m_image = std::move(decoded);
                    emit self->finished();
                }, Qt::QueuedConnection);
            });
            return;
        }

        // 2. HTTP / HTTPS remote URLs (asynchronous QNetworkAccessManager)
        if (src.startsWith(QStringLiteral("http://"), Qt::CaseInsensitive) ||
            src.startsWith(QStringLiteral("https://"), Qt::CaseInsensitive)) {
            if (!nam) {
                QMetaObject::invokeMethod(this, [this] { emit finished(); }, Qt::QueuedConnection);
                return;
            }
            QNetworkRequest req{QUrl(src)};
            req.setAttribute(QNetworkRequest::RedirectPolicyAttribute, QNetworkRequest::NoLessSafeRedirectPolicy);
            QNetworkReply* reply = nam->get(req);
            QObject::connect(reply, &QNetworkReply::finished, this, [this, reply, maxSide, templated, tint] {
                QByteArray data;
                if (reply->error() == QNetworkReply::NoError) {
                    data = reply->readAll();
                } else {
                    m_error = reply->errorString();
                }
                reply->deleteLater();
                if (!data.isEmpty()) {
                    m_image = DecodeBytesToImage(data, m_requestedSize, maxSide, templated, tint);
                }
                emit finished();
            });
            return;
        }

        // 3. Local file:// URL or asset/resource path
        QString localPath;
        if (auto fp = Host::FilePath(raw)) {
            localPath = *fp;
        } else {
            QString base = QCoreApplication::applicationDirPath();
            QStringList candidates{
                src,
                base + QStringLiteral("/resources/") + src,
                base + QStringLiteral("/assets/") + src,
                QDir::currentPath() + QStringLiteral("/resources/") + src,
                QDir::currentPath() + QStringLiteral("/assets/") + src,
            };
            for (QString const& cand : candidates) {
                if (QFileInfo::exists(cand)) {
                    localPath = cand;
                    break;
                }
            }
        }

        if (!localPath.isEmpty()) {
            QFile file(localPath);
            if (file.open(QIODevice::ReadOnly)) {
                m_image = DecodeBytesToImage(file.readAll(), m_requestedSize, maxSide, templated, tint);
            }
        }
        QMetaObject::invokeMethod(this, [this] { emit finished(); }, Qt::QueuedConnection);
    }

    QQuickTextureFactory* textureFactory() const override {
        return QQuickTextureFactory::textureFactoryForImage(m_image);
    }

    QString errorString() const override { return m_error; }

private:
    QSize m_requestedSize;
    QImage m_image;
    QString m_error;
};

class BernImageProvider : public QQuickAsyncImageProvider {
public:
    BernImageProvider() : m_nam(new QNetworkAccessManager()) {}
    ~BernImageProvider() override { delete m_nam; }

    QQuickImageResponse* requestImageResponse(QString const& id, QSize const& requestedSize) override {
        return new BernImageResponse(id, requestedSize, m_nam);
    }

private:
    QNetworkAccessManager* m_nam = nullptr;
};

}  // namespace

// ---------------------------------------------------------------------------
// QQmlEngine singleton & cached QQmlComponent factory

QQmlEngine* Engine() {
    static QQmlEngine* engine = [] {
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

QObject* CreateQmlObject(char const* qrcPath, char const* fallbackQml, QObject* parent) {
    static std::unordered_map<std::string, QQmlComponent*> cache;
    auto* eng = Engine();
    std::string key = qrcPath ? std::string(qrcPath) : std::string();
    if (key.empty() && fallbackQml) key = std::string("inline:") + fallbackQml;

    QQmlComponent* comp = nullptr;
    if (!key.empty()) {
        if (auto it = cache.find(key); it != cache.end()) {
            comp = it->second;
        }
    }
    if (!comp && qrcPath && *qrcPath) {
        auto* candidate = new QQmlComponent(eng, QUrl(QString::fromUtf8(qrcPath)), QQmlComponent::PreferSynchronous);
        if (!candidate->isError() && candidate->status() == QQmlComponent::Ready) {
            comp = candidate;
            cache.emplace(key, comp);
        } else {
            delete candidate;
        }
    }
    if (!comp && fallbackQml && *fallbackQml) {
        std::string fbKey = std::string("inline:") + fallbackQml;
        if (auto it = cache.find(fbKey); it != cache.end()) {
            comp = it->second;
        } else {
            auto* fb = new QQmlComponent(eng);
            fb->setData(QByteArray(fallbackQml), QUrl(QStringLiteral("qrc:/Bern/inline.qml")));
            if (!fb->isError() && fb->status() == QQmlComponent::Ready) {
                comp = fb;
                cache.emplace(std::move(fbKey), comp);
            } else {
                Report("qml component error: " + Utf8(fb->errorString()));
                delete fb;
            }
        }
    }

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

void QmlNativeBridge::SetProp(QString const& key, QVariant const& val) {
    if (m_props.value(key) == val) return;
    m_props.insert(key, val);
    emit propsChanged();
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

void Parent::Clear(bool /*immediate*/) const {
    if (!region) return;
    std::vector<QQuickItem*> elements;
    region->Elements(elements);
    region->items.clear();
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
