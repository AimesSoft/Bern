// Bern runtime for Linux / Qt 6: WindowManager (QQuickWindow lifecycle,
// flags, frame persistence, attached strips, fullscreen/immersive, idle
// detection, close protocol, facts reporting), MenuBarArea, StatusArea
// (QSystemTrayIcon + XDG autostart), CLI IPC SessionCommand handler,
// development snapshots, and 3-arg `bern::qt::Run(argc, argv, AppDef)`.
// Generated build input; do not edit.

#include "bern_qt.h"

#include <QBuffer>
#include <QDateTime>
#include <QDir>
#include <QElapsedTimer>
#include <QFile>
#include <QFileInfo>
#include <QJsonDocument>
#include <QJsonObject>
#include <QKeyEvent>
#include <QMessageBox>
#include <QPixmap>
#include <QScreen>
#include <QStandardPaths>
#include <QTimer>
#ifdef QT_DBUS_LIB
#include <QDBusConnection>
#include <QDBusInterface>
#include <QDBusObjectPath>
#include <QDBusReply>
#include <QVariantMap>
#endif

#include <algorithm>
#include <cmath>
#include <memory>
#include <unordered_set>
#include <vector>

namespace bern::qt {

static bool IsOpenEscapePopupObject(QObject const* obj) {
    if (!obj || !obj->inherits("QQuickPopup")) return false;
    if (obj->inherits("QQuickToolTip")) return false;
    char const* cls = obj->metaObject() ? obj->metaObject()->className() : nullptr;
    if (cls && std::strstr(cls, "BernToolTip") != nullptr) return false;
    return obj->property("visible").toBool() || obj->property("opened").toBool();
}

static bool HasOpenEscapePopup(QQuickWindow* window) {
    if (!window) return false;
    std::vector<QObject*> stack;
    std::unordered_set<QObject const*> visited;
    auto push = [&](QObject* obj) {
        if (obj && visited.insert(obj).second) stack.push_back(obj);
    };
    push(window);
    if (QQuickItem* content = window->contentItem()) {
        push(content);
        if (QQuickItem* rootParent = content->parentItem()) push(rootParent);
    }
    if (QObject* overlay = window->property("overlay").value<QObject*>()) {
        push(overlay);
    }
    if (QQuickItem* focused = window->activeFocusItem()) {
        for (QQuickItem* cur = focused; cur; cur = cur->parentItem()) push(cur);
    }
    while (!stack.empty()) {
        QObject* current = stack.back();
        stack.pop_back();
        if (IsOpenEscapePopupObject(current)) return true;
        // Traverse both QObject children (covers QQuickPopup owned by any QQuickItem,
        // such as BernPopup, BernDialog, BernDrawer, or ComboBox.popup) and QQuickItem
        // visual children (covers BernBoxItem/CreateQmlItem trees that only call
        // setParentItem without setting QObject::parent).
        for (QObject* child : current->children()) push(child);
        if (auto* item = qobject_cast<QQuickItem*>(current)) {
            for (QQuickItem* visualChild : item->childItems()) push(visualChild);
            if (item->inherits("QQuickComboBox")) {
                if (QObject* popup = item->property("popup").value<QObject*>()) push(popup);
            }
        }
    }
    return false;
}

struct Fault {
    std::string code;
    std::string message;
};

struct CloseResult {
    static constexpr uint32_t Closed = 0, Rejected = 1, ConfirmationRequired = 2;
    uint32_t outcome = Closed;
    std::string window;
    std::optional<std::string> confirmation;
    uint64_t draftRevision = 0;
    std::vector<uint32_t> decisions;
    std::optional<std::string> message;
    std::optional<std::string> reason;

    Value ToValue() const {
        auto optStr = [](std::optional<std::string> const& s) {
            return s ? Value::Some(Value::Text(*s)) : Value::None();
        };
        Values choices;
        for (auto d : decisions) choices.push_back(Value::Enum(d));
        return Value::Record({
            Value::Enum(outcome),
            Value::Text(window),
            optStr(confirmation),
            Value::Int(static_cast<int64_t>(draftRevision)),
            Value::List(std::move(choices)),
            optStr(message),
            optStr(reason),
        });
    }
};

// ---------------------------------------------------------------------------
// Config / persistence helpers

namespace {

QString ConfigDir() {
    QString base = qEnvironmentVariable("XDG_CONFIG_HOME");
    if (base.isEmpty()) base = QDir::homePath() + QStringLiteral("/.config");
    QString bundle = (app && !app->catalog.bundleId.empty()) ? Wide(app->catalog.bundleId) : QStringLiteral("bern-app");
    QString dir = base + QLatin1Char('/') + bundle;
    QDir().mkpath(dir);
    return dir;
}

QString WindowsJsonPath() {
    return ConfigDir() + QStringLiteral("/windows.json");
}

QJsonObject LoadWindowsJson() {
    QFile f(WindowsJsonPath());
    if (!f.open(QIODevice::ReadOnly)) return {};
    auto doc = QJsonDocument::fromJson(f.readAll());
    return doc.isObject() ? doc.object() : QJsonObject{};
}

void SaveWindowsJson(QJsonObject const& obj) {
    QFile f(WindowsJsonPath());
    if (f.open(QIODevice::WriteOnly | QIODevice::Truncate)) {
        f.write(QJsonDocument(obj).toJson(QJsonDocument::Compact));
    }
}

QString FrameKey(std::string const& id, std::string const& key) {
    return key.empty() ? Wide(id) : Wide(id + "#" + key);
}

QString AutostartDesktopPath() {
    QString base = qEnvironmentVariable("XDG_CONFIG_HOME");
    if (base.isEmpty()) base = QDir::homePath() + QStringLiteral("/.config");
    QString dir = base + QStringLiteral("/autostart");
    QDir().mkpath(dir);
    QString bundle = (app && !app->catalog.bundleId.empty()) ? Wide(app->catalog.bundleId) : QStringLiteral("bern-app");
    return dir + QLatin1Char('/') + bundle + QStringLiteral(".desktop");
}

void ReleaseKeepScreenOn(Win& win) {
#ifdef QT_DBUS_LIB
    if (QCoreApplication::instance() != nullptr) {
        auto bus = QDBusConnection::sessionBus();
        if (win.screenSaverCookie != 0) {
            uint cookie = win.screenSaverCookie;
            win.screenSaverCookie = 0;
            if (bus.isConnected()) {
                QDBusInterface ss(
                    QStringLiteral("org.freedesktop.ScreenSaver"),
                    QStringLiteral("/org/freedesktop/ScreenSaver"),
                    QStringLiteral("org.freedesktop.ScreenSaver"),
                    bus);
                ss.setTimeout(500);
                if (ss.isValid()) {
                    ss.call(QStringLiteral("UnInhibit"), cookie);
                }
            }
        }
        if (!win.portalInhibitHandle.isEmpty()) {
            QString handlePath = win.portalInhibitHandle;
            win.portalInhibitHandle.clear();
            if (bus.isConnected()) {
                QDBusInterface req(
                    QStringLiteral("org.freedesktop.portal.Desktop"),
                    handlePath,
                    QStringLiteral("org.freedesktop.portal.Request"),
                    bus);
                req.setTimeout(500);
                if (req.isValid()) {
                    req.call(QStringLiteral("Close"));
                }
            }
        }
    } else {
        win.screenSaverCookie = 0;
        win.portalInhibitHandle.clear();
    }
#endif
    win.screenInhibited = false;
}

void SyncKeepScreenOn(Win& win) {
    bool want = !win.closed && !win.parked && win.keepScreenOnRequested &&
        win.window && win.window->isVisible() && win.window->isActive() &&
        !(win.window->windowStates() & Qt::WindowMinimized);
    if (want == win.screenInhibited) return;

#ifdef QT_DBUS_LIB
    if (!want) {
        ReleaseKeepScreenOn(win);
        return;
    }
    qint64 nowMs = QDateTime::currentMSecsSinceEpoch();
    if (win.inhibitRetryAfterMs > nowMs) return;

    auto bus = QDBusConnection::sessionBus();
    if (!bus.isConnected()) {
        win.inhibitRetryAfterMs = nowMs + 10000;
        return;
    }
    QString appName = (app && !app->catalog.bundleId.empty())
        ? Wide(app->catalog.bundleId)
        : QStringLiteral("bern-app");
    QString reason = QStringLiteral("Keeping screen awake");
    // Prefer org.freedesktop.ScreenSaver (KDE Plasma / X11 / Wayland).
    QDBusInterface ss(
        QStringLiteral("org.freedesktop.ScreenSaver"),
        QStringLiteral("/org/freedesktop/ScreenSaver"),
        QStringLiteral("org.freedesktop.ScreenSaver"),
        bus);
    ss.setTimeout(500);
    if (ss.isValid()) {
        QDBusReply<uint> reply = ss.call(QStringLiteral("Inhibit"), appName, reason);
        if (reply.isValid() && reply.value() != 0) {
            win.screenSaverCookie = reply.value();
            win.screenInhibited = true;
            win.inhibitRetryAfterMs = 0;
            return;
        }
    }
    // Fallback: XDG Desktop Portal Inhibit (flag 8 = Idle).
    QDBusInterface portal(
        QStringLiteral("org.freedesktop.portal.Desktop"),
        QStringLiteral("/org/freedesktop/portal/desktop"),
        QStringLiteral("org.freedesktop.portal.Inhibit"),
        bus);
    portal.setTimeout(500);
    if (portal.isValid()) {
        QVariantMap opts;
        opts.insert(QStringLiteral("reason"), reason);
        QDBusReply<QDBusObjectPath> reply = portal.call(
            QStringLiteral("Inhibit"), QString(), static_cast<uint>(8), opts);
        if (reply.isValid() && !reply.value().path().isEmpty()) {
            win.portalInhibitHandle = reply.value().path();
            win.screenInhibited = true;
            win.inhibitRetryAfterMs = 0;
            return;
        }
    }
    // Neither ScreenSaver nor Portal Inhibit is available: back off to avoid
    // repeated synchronous D-Bus stalls on focus/state changes.
    win.inhibitRetryAfterMs = nowMs + 10000;
#else
    (void)want;
    win.screenInhibited = false;
#endif
}

std::string LayoutSizeForWidth(double width) {
    double compact = (app && app->catalog.compactBelow) ? *app->catalog.compactBelow : 600.0;
    double medium = (app && app->catalog.mediumBelow) ? *app->catalog.mediumBelow : 840.0;
    double expanded = (app && app->catalog.expandedBelow) ? *app->catalog.expandedBelow : 1200.0;
    if (width < compact) return "compact";
    if (width < medium) return "medium";
    if (width < expanded) return "expanded";
    return "large";
}

QIcon LoadAppIcon(QString const& explicitPath = QString()) {
    QString base = QCoreApplication::applicationDirPath();
    QStringList candidates;
    if (!explicitPath.isEmpty()) {
        candidates << explicitPath << (base + QLatin1Char('/') + explicitPath)
                   << (base + QStringLiteral("/resources/") + explicitPath);
    }
    if (app && !app->catalog.id.empty()) {
        candidates << (base + QStringLiteral("/resources/icon.png"))
                   << (base + QStringLiteral("/assets/icon.png"))
                   << (base + QStringLiteral("/") + Wide(app->catalog.id) + QStringLiteral(".png"));
    }
    for (QString const& c : candidates) {
        if (QFileInfo::exists(c)) {
            QIcon icon(c);
            if (!icon.isNull()) return icon;
        }
    }
    return QIcon::fromTheme(QStringLiteral("application-x-executable"));
}

}  // namespace

// ---------------------------------------------------------------------------
// Win methods

Win::~Win() {
    ReleaseKeepScreenOn(*this);
}

Cell<Value>& Win::CellOf(Field field) {
    auto found = cells.find(field.session);
    if (found != cells.end() && field.field < static_cast<int>(found->second.size())) {
        return found->second[static_cast<size_t>(field.field)];
    }
    if (attachedHost) return attachedHost->CellOf(field);
    static Cell<Value> none;
    return none;
}

bool Win::Write(Field field, Value const& written) {
    if (!app || field.session < 0 || static_cast<size_t>(field.session) >= app->catalog.sessions.size()) return false;
    auto const& session = app->catalog.sessions[static_cast<size_t>(field.session)];
    if (field.field < 0 || static_cast<size_t>(field.field) >= session.fields.size()) return false;
    auto const& type = session.fields[static_cast<size_t>(field.field)].second;

    Value value = written;
    if (type.kind == BType::Kind::Float && value.kind == Value::Kind::Int) {
        value = Value::Float(static_cast<double>(value.i));
    } else if (type.kind == BType::Kind::Int && value.kind == Value::Kind::Float) {
        value = Value::Int(static_cast<int64_t>(std::llround(value.f)));
    }

    if (Host::handle) {
        auto bytes = Codec::ToBytes(value, type, app->catalog.types);
        auto reply = Host::Take(bern_session_set(Host::handle, static_cast<uint32_t>(kind), generation,
            static_cast<uint32_t>(field.session), static_cast<uint32_t>(field.field), bytes.data(), bytes.size()));
        Reader reader(reply);
        if (auto failure = Host::Status(reply, reader)) {
            bern::Report(failure->code + ": " + failure->message);
            return false;
        }
    }
    Reactive::Batch([&] { CellOf(field).Set(value); });
    Snapshot::Schedule();
    return true;
}

void Win::Fail(Failure const& failure) {
    bern::Report("command failed (" + failure.code + "): " + failure.message);
    if (!window) return;
    QQuickItem* layer = toastLayer ? toastLayer.data()
                                   : (overlay ? overlay.data() : window->contentItem());
    if (!layer) return;

    QQuickItem* bar = CreateQmlItem(nullptr,
        "import QtQuick; Rectangle { radius: 8; border.width: 1; z: 1000; }", layer);
    if (!bar) return;
    bool dark = B::IsDark(this);
    QColor errCol = B::ColorOf(this, dark, B::Paint("status.error"));
    bar->setProperty("color", B::ColorOf(this, dark, B::Paint("surface.raised")));
    SetQmlProp(bar, "border.color", errCol);

    auto* row = new BernBoxItem(BoxMode::Row, bar);
    row->gap = 8.0;
    row->padLeft = row->padRight = 14.0;
    row->padTop = row->padBottom = 10.0;
    row->crossV = Align::Center;

    QString text = Text::Tr("bern.alert.failed") + QStringLiteral(": ") + Wide(failure.message);
    QQuickItem* lbl = CreateQmlItem(nullptr,
        "import QtQuick; import QtQuick.Controls; Label { wrapMode: Text.Wrap; }");
    if (lbl) {
        lbl->setProperty("text", text);
        lbl->setProperty("color", errCol);
        Parent::Of(row).Add(lbl);
    }

    double bw = std::min(std::max(220.0, row->implicitWidth() + 28.0), std::max(220.0, layer->width() - 32.0));
    double bh = std::max(38.0, row->implicitHeight() + 20.0);
    bar->setWidth(bw);
    bar->setHeight(bh);
    row->setWidth(bw);
    row->setHeight(bh);
    bar->setX((layer->width() - bw) * 0.5);
    bar->setY(16.0);

    QPointer<QQuickItem> weakBar(bar);
    QTimer::singleShot(5500, bar, [weakBar] {
        if (weakBar) weakBar->deleteLater();
    });
}

double Win::Scale() const {
    return window ? window->effectiveDevicePixelRatio() : 1.0;
}

Facts Win::CurrentFacts() {
    Facts f;
    if (!window) return f;
    Qt::WindowStates st = window->windowStates();
    bool visible = window->isVisible();
    bool minimized = (st & Qt::WindowMinimized) != 0;
    bool maximizedFlag = (st & Qt::WindowMaximized) != 0;
    bool fullFlag = (st & Qt::WindowFullScreen) != 0;

    f.visibility = !visible ? 2 : (minimized ? 1 : 0);
    f.size = fullFlag ? 2 : (maximizedFlag ? 1 : 0);
    f.focused = focused || window->isActive();

    QRect geo = window->geometry();
    f.x = geo.x();
    f.y = geo.y();
    f.width = geo.width();
    f.height = geo.height();

    if (f.visibility == 1 && lastFrame) {
        f.x = (*lastFrame)[0];
        f.y = (*lastFrame)[1];
        f.width = (*lastFrame)[2];
        f.height = (*lastFrame)[3];
    } else if (f.visibility == 0) {
        lastFrame = {f.x, f.y, f.width, f.height};
    }

    auto const& def = Def();
    bool resizable = def.resizable != 3;
    f.actions = (1u << 0) | (1u << 1);  // activate, close
    if (f.visibility == 0) f.actions |= (1u << 2);  // minimize
    if (f.visibility == 1 || f.size != 0) f.actions |= (1u << 3);  // restore
    if (resizable && f.size == 0 && f.visibility == 0) f.actions |= (1u << 4);  // maximize
    if (f.size == 0 && f.visibility == 0) f.actions |= (1u << 5);  // move
    if (resizable && f.size == 0 && f.visibility == 0) f.actions |= (1u << 6);  // resize
    return f;
}

void Win::Report() {
    if (closed || !Host::handle || !window || attachedHost) return;
    Facts f = CurrentFacts();
    bern_window_facts(Host::handle, static_cast<uint32_t>(kind), generation, 0,
        f.visibility, f.size, f.x, f.y, f.width, f.height, f.focused ? 1 : 0, f.actions);

    auto pendingWaits = std::move(waits);
    waits.clear();
    for (auto& [cond, complete] : pendingWaits) {
        if (!cond || cond(f)) {
            if (complete) complete(std::nullopt);
        } else {
            waits.emplace_back(std::move(cond), std::move(complete));
        }
    }
}

void Win::ScheduleReport() {
    if (closed || reportQueued) return;
    reportQueued = true;
    std::weak_ptr<bool> alive(life);
    Host::Post([this, alive] {
        if (alive.expired() || closed) return;
        reportQueued = false;
        Report();
    });
}

void Win::Perform(std::function<void()> change, std::function<bool(Facts const&)> satisfied,
    std::function<void(std::optional<Failure> const&)> complete) {
    if (change) change();
    Facts now = CurrentFacts();
    if (!satisfied || satisfied(now)) {
        Report();
        if (complete) complete(std::nullopt);
        return;
    }
    auto done = std::make_shared<bool>(false);
    auto finish = [done, complete = std::move(complete)](std::optional<Failure> const& fail) {
        if (*done) return;
        *done = true;
        if (complete) complete(fail);
    };
    waits.emplace_back(std::move(satisfied), finish);
    std::weak_ptr<bool> alive(life);
    Host::After(std::chrono::milliseconds(400), [this, alive, finish] {
        if (!alive.expired() && !closed) Report();
        finish(std::nullopt);
    });
}

// ---------------------------------------------------------------------------
// MenuBarArea implementation

namespace MenuBarArea {

void Menu::Item(Ctx const& c, B::MenuItemDef const& def) {
    if (!native) return;
    B::PopulateMenu(native, c, {def}, false);
    if (!win || (!def.boundShortcut && (!def.shortcut || !*def.shortcut))) return;
    Ctx const& itemCtx = def.ctx ? *def.ctx : c;
    auto reg = std::make_shared<Win::ShortcutReg>();
    reg->id = win->nextShortcutId++;
    reg->enabled = [itemCtx, en = def.enabled] {
        return !en || Reactive::Untrack([&] { return bern::R::Truthy(en(itemCtx)); });
    };
    reg->trigger = [itemCtx, def] {
        if (def.paste) {
            QString clip = QGuiApplication::clipboard() ? QGuiApplication::clipboard()->text() : QString();
            itemCtx.Write(*def.paste, Value::Text(Utf8(clip)));
            if (def.action) def.action(itemCtx);
            return;
        }
        if (def.pick || def.save) {
            B::PickFileForField(itemCtx, def.pick, def.save, def.suggestedName, def.files, def.action);
            return;
        }
        if (def.action) def.action(itemCtx);
    };
    if (def.boundShortcut) {
        Reactive::Run([reg, itemCtx, bound = def.boundShortcut] {
            reg->seq = B::ParseShortcut(bound(itemCtx));
        });
    } else {
        reg->seq = B::ParseShortcut(Wide(def.shortcut));
    }
    win->shortcuts.push_back(reg);
    Win* w = win;
    int64_t regId = reg->id;
    Reactive::OnCleanup([w, regId] {
        if (!w || w->closed) return;
        std::erase_if(w->shortcuts, [regId](auto const& r) { return r && r->id == regId; });
    });
}

void Menu::Sub(QString const& label, std::function<void(Menu&)> build) {
    if (!native) return;
    QMenu* sub = native->addMenu(label);
    Menu child{sub, win};
    if (build) build(child);
}

void Menu::Divider() {
    if (native) native->addSeparator();
}

void Builder::Menu(char const* role, QString const& label, std::function<void(MenuBarArea::Menu&)> build) {
    if (!bar) return;
    QString title = label;
    QString bucket;
    if (role && *role) {
        std::string_view r(role);
        if (r == "file") {
            bucket = QStringLiteral("file");
            if (title.isEmpty()) title = Text::Tr("bern.menu.file");
        } else if (r == "edit") {
            bucket = QStringLiteral("edit");
            if (title.isEmpty()) title = Text::Tr("bern.menu.edit");
        } else if (r == "view") {
            bucket = QStringLiteral("view");
            if (title.isEmpty()) title = Text::Tr("bern.menu.view");
        } else if (r == "window") {
            bucket = QStringLiteral("window");
            if (title.isEmpty()) title = Text::Tr("bern.window.switcher");
        } else if (r == "help" || r == "about") {
            bucket = QStringLiteral("help");
            if (title.isEmpty()) title = Text::Tr("bern.menu.help");
        } else if (r == "app") {
            bucket = QStringLiteral("app");
            if (title.isEmpty() && app && !app->catalog.name.empty()) title = Text::Tr(app->catalog.name.c_str());
        } else {
            bucket = QString::fromUtf8(role);
            if (title.isEmpty()) title = bucket;
        }
    }

    // Check if an existing menu shares the same standard role bucket (e.g., `help` + `about`).
    QMenu* existing = nullptr;
    if (!bucket.isEmpty()) {
        for (QAction* act : bar->actions()) {
            if (act->menu() && act->menu()->property("bernMenuBucket").toString() == bucket) {
                existing = act->menu();
                break;
            }
        }
    }

    if (existing) {
        int before = existing->actions().size();
        MenuBarArea::Menu wrapper{existing, win};
        if (before > 0) existing->addSeparator();
        if (build) build(wrapper);
        // Remove trailing separator if nothing was added.
        if (existing->actions().size() == before + 1 && !existing->actions().isEmpty() &&
            existing->actions().last()->isSeparator()) {
            existing->removeAction(existing->actions().last());
        }
        return;
    }

    auto* probe = new QMenu(title, bar);
    if (!bucket.isEmpty()) probe->setProperty("bernMenuBucket", bucket);
    MenuBarArea::Menu wrapper{probe, win};
    if (build) build(wrapper);
    if (probe->actions().isEmpty()) {
        delete probe;
        return;
    }
    bar->addMenu(probe);
}

void Mount(Win& win, bool unifiedChrome) {
    if (!app || !app->menuBar || !app->menuBar->build || !win.host) return;
    double barH = unifiedChrome ? 32.0 : 28.0;
    auto* strip = new BernBoxItem(BoxMode::Row);
    strip->fillWidth = true;
    strip->fixedHeight = barH;
    strip->gap = 2.0;
    strip->padLeft = 8.0;
    strip->padRight = unifiedChrome ? 4.0 : 8.0;
    strip->padTop = 2.0;
    strip->padBottom = 2.0;
    strip->crossV = Align::Center;
    win.menuBarProxy = strip;

    QQuickItem* stripBg = CreateQmlItem(nullptr,
        "import QtQuick; Rectangle { property bool bernBackground: true; anchors.fill: parent; }");
    if (stripBg) {
        stripBg->setZ(-100);
        stripBg->setParentItem(strip);
    }

    auto* menuRow = new BernBoxItem(BoxMode::Row);
    menuRow->gap = 2.0;
    menuRow->crossV = Align::Center;
    Parent::Of(strip).Add(menuRow);

    if (unifiedChrome) {
        Ctx chromeCtx;
        chromeCtx.win = &win;
        chromeCtx.comp = win.Def().id;
        B::WindowDragArea(Parent::Of(strip), chromeCtx, [barH](Parent const& dp, Ctx const&) {
            auto* fill = new BernBoxItem(BoxMode::Free);
            fill->fillWidth = true;
            fill->fixedHeight = barH - 4.0;
            dp.Add(fill);
        });
        B::WindowButtons(Parent::Of(strip), chromeCtx);
    }

    auto* bar = new QMenuBar();
    win.menuBar = bar;

    QPointer<BernBoxItem> weakStrip(strip);
    QPointer<BernBoxItem> weakMenuRow(menuRow);
    QPointer<QQuickItem> weakBg(stripBg);
    QPointer<QMenuBar> weakBar(bar);
    Win* winPtr = &win;

    auto rebuild = [weakStrip, weakMenuRow, weakBg, weakBar, winPtr] {
        if (!weakStrip || !weakMenuRow || !weakBar || !winPtr || winPtr->closed || !app || !app->menuBar) return;
        bool dark = B::IsDark(winPtr);
        if (weakBg) weakBg->setProperty("color", B::ColorOf(winPtr, dark, B::Paint("surface.panel")));
        QColor fg = B::ColorOf(winPtr, dark, B::Paint("text.primary"));
        weakBar->clear();
        Parent::Of(weakMenuRow.data()).Clear(true);

        Ctx ctx;
        ctx.win = winPtr;
        ctx.comp = winPtr->Def().id;
        Builder builder{weakBar.data(), winPtr};
        app->menuBar->build(ctx, builder);

        for (QAction* topAct : weakBar->actions()) {
            QMenu* subMenu = topAct->menu();
            if (!subMenu || subMenu->actions().isEmpty()) continue;
            QQuickItem* btn = CreateQmlItem("qrc:/Bern/BernButton.qml",
                "import QtQuick; import QtQuick.Controls; Button { flat: true; }");
            if (!btn) continue;
            btn->setProperty("bernOwnWidth", true);
            btn->setProperty("text", topAct->text());
            btn->setProperty("prominence", QStringLiteral("quiet"));
            btn->setProperty("cornerRadius", 4.0);
            btn->setProperty("hasCustomFg", true);
            btn->setProperty("fgColor", fg);
            btn->setProperty("bernFixedH", 24.0);
            QPointer<QQuickItem> weakBtn(btn);
            QPointer<QMenu> weakMenu(subMenu);
            ConnectQml(btn, SIGNAL(clicked()), btn, [weakBtn, weakMenu] {
                if (!weakMenu) return;
                QPoint pos = QCursor::pos();
                if (weakBtn && weakBtn->window()) {
                    QPointF pt = weakBtn->mapToScene(QPointF(0, weakBtn->height()));
                    pos = weakBtn->window()->mapToGlobal(pt.toPoint());
                }
                weakMenu->exec(pos);
            });
            Parent::Of(weakMenuRow.data()).Add(btn);
        }
        weakMenuRow->MarkDirty();
        weakStrip->MarkDirty();
    };

    Reactive::Run([rebuild] {
        Text::Language();
        B::themeTick.Get();
        rebuild();
    });
    Reactive::Run([weakStrip, winPtr] {
        if (!weakStrip || !winPtr || winPtr->closed) return;
        weakStrip->setVisible(!winPtr->immersive.Get());
    });
    Parent::Of(win.host).Add(strip);
}

}  // namespace MenuBarArea

// ---------------------------------------------------------------------------
// WindowManager

namespace WindowManager {

using Complete = std::function<void(std::optional<Failure> const&)>;

std::vector<std::shared_ptr<Win>> all;
std::vector<std::shared_ptr<Win>> parkedPool;
bool quitPending = false;
constexpr size_t kMaxParkedAuxWindows = 2;
constexpr int kAuxSurfaceTrimMs = 300;

static bool IsReusableAuxiliary(Win const& win) {
    if (!app || win.attachedHost || !win.key.empty()) return false;
    auto const& def = win.Def();
    if (!def.reusable || def.id == app->catalog.primary) return false;
    if (def.dialog || def.multi || !def.overlay.empty() || !win.attachedChildren.empty()) return false;
    if (StatusArea::IsStatusPanel(win)) return false;
    return true;
}

static WindowDef const* FindDef(std::string const& kindId, int& outIdx) {
    if (!app) return nullptr;
    for (size_t i = 0; i < app->windows.size(); ++i) {
        if (app->windows[i].id == kindId) {
            outIdx = static_cast<int>(i);
            return &app->windows[i];
        }
    }
    return nullptr;
}

std::shared_ptr<Win> Default() {
    if (!all.empty()) return all.front();
    throw Fault{"target_not_found", "no open window"};
}

std::shared_ptr<Win> Named(std::string const& target) {
    for (auto const& w : all) {
        if (w->id == target || w->Def().id == target) return w;
    }
    throw Fault{"target_not_found", "no open window `" + target + "`"};
}

std::shared_ptr<Win> NamedOrKeyed(std::string const& target, std::string const& key) {
    for (auto const& w : all) {
        if (w->Def().id == target && w->key == key) return w;
        if (key.empty() && w->id == target) return w;
    }
    throw Fault{"target_not_found", "no open window `" + target + "`"};
}

bool OverlayActive(std::string const& overlayId) {
    if (overlayId.empty()) return false;
    double x = 0, y = 0, w = 0, h = 0;
    return bern_overlay_rect(reinterpret_cast<uint8_t const*>(overlayId.data()), overlayId.size(), &x, &y, &w, &h) != 0;
}

static bool PlaceBesideOverlay(Win& win) {
    auto const& def = win.Def();
    if (def.overlay.empty() || !win.window) return false;
    bool isWayland = QGuiApplication::platformName().contains(QStringLiteral("wayland"), Qt::CaseInsensitive);
    if (isWayland) return false;

    double ox = 0.0, oy = 0.0, ow = 0.0, oh = 0.0;
    if (!bern_overlay_rect(reinterpret_cast<uint8_t const*>(def.overlay.data()), def.overlay.size(),
            &ox, &oy, &ow, &oh) ||
        ow <= 0.0 || oh <= 0.0) {
        return false;
    }

    int winW = win.window->width();
    int winH = win.window->height();
    if (winW <= 0) winW = static_cast<int>(std::lround(def.width.value_or(320.0)));
    if (winH <= 0) winH = static_cast<int>(std::lround(def.height.value_or(240.0)));

    QRect overlayRect(
        static_cast<int>(std::lround(ox)),
        static_cast<int>(std::lround(oy)),
        static_cast<int>(std::lround(ow)),
        static_cast<int>(std::lround(oh)));
    QScreen* screen = QGuiApplication::screenAt(overlayRect.center());
    if (!screen) screen = QGuiApplication::primaryScreen();
    QRect avail = screen ? screen->availableGeometry() : QRect(0, 0, 1920, 1080);

    constexpr int kGap = 8;
    constexpr int kMargin = 8;
    int minX = avail.left() + kMargin;
    int maxX = std::max(minX, avail.right() - winW - kMargin + 1);
    int x = std::clamp(overlayRect.center().x() - winW / 2, minX, maxX);

    int minY = avail.top() + kMargin;
    int maxY = std::max(minY, avail.bottom() - winH - kMargin + 1);
    int aboveY = overlayRect.top() - kGap - winH;
    int belowY = overlayRect.bottom() + 1 + kGap;
    int y = minY;
    if (aboveY >= minY) {
        y = std::clamp(aboveY, minY, maxY);
    } else if (belowY + winH <= avail.bottom() - kMargin + 1) {
        y = std::clamp(belowY, minY, maxY);
    } else {
        int roomAbove = overlayRect.top() - avail.top();
        int roomBelow = avail.bottom() - overlayRect.bottom();
        y = std::clamp(roomAbove >= roomBelow ? aboveY : belowY, minY, maxY);
    }

    win.window->setPosition(x, y);
    return true;
}

static void SavePersistedFrame(Win const& win) {
    auto const& def = win.Def();
    if (!def.persistFrame || !win.window || win.attachedHost) return;
    if (win.window->windowStates() & (Qt::WindowMinimized | Qt::WindowMaximized | Qt::WindowFullScreen)) return;
    QRect g = win.window->geometry();
    if (g.width() <= 0 || g.height() <= 0) return;
    QJsonObject root = LoadWindowsJson();
    QJsonObject entry;
    entry.insert(QStringLiteral("x"), g.x());
    entry.insert(QStringLiteral("y"), g.y());
    entry.insert(QStringLiteral("width"), g.width());
    if (!def.dynamicHeight && def.resizable != 1 && def.resizable != 3) {
        entry.insert(QStringLiteral("height"), g.height());
    }
    root.insert(FrameKey(def.id, win.key), entry);
    SaveWindowsJson(root);
}

static void RestorePersistedFrame(Win& win) {
    auto const& def = win.Def();
    if (!def.persistFrame || !win.window || win.attachedHost) return;
    QJsonObject root = LoadWindowsJson();
    QString k = FrameKey(def.id, win.key);
    if (!root.contains(k) || !root.value(k).isObject()) return;
    QJsonObject e = root.value(k).toObject();
    if (!e.contains(QStringLiteral("x")) || !e.contains(QStringLiteral("y")) || !e.contains(QStringLiteral("width"))) return;
    int x = e.value(QStringLiteral("x")).toInt();
    int y = e.value(QStringLiteral("y")).toInt();
    double wDip = e.value(QStringLiteral("width")).toDouble();
    if (def.minWidth) wDip = (std::max)(wDip, *def.minWidth);
    if (def.maxWidth) wDip = (std::min)(wDip, *def.maxWidth);
    int w = static_cast<int>(std::lround(wDip));
    bool allowH = !def.dynamicHeight && def.resizable != 1 && def.resizable != 3;
    int h = win.window->height();
    if (allowH && e.contains(QStringLiteral("height"))) {
        double hDip = e.value(QStringLiteral("height")).toDouble();
        if (hDip > 0.0) {
            if (def.minHeight) hDip = (std::max)(hDip, *def.minHeight);
            if (def.maxHeight) hDip = (std::min)(hDip, *def.maxHeight);
            h = static_cast<int>(std::lround(hDip));
        }
    }
    if (w > 40 && h > 20) {
        win.restoringFrame = true;
        win.snapHasLastTarget = true;
        win.snapLastTarget = QPoint(x, y);
        win.snapSuppressUntilMs = QDateTime::currentMSecsSinceEpoch() + 250;
        win.window->setGeometry(x, y, w, h);
        win.restoringFrame = false;
    }
}

static void RepositionAttached(Win& host);

static bool IsWaylandPlatform() {
    return QGuiApplication::platformName().contains(QStringLiteral("wayland"), Qt::CaseInsensitive);
}

static QScreen* ScreenForWindowRect(QWindow const* window, QRect const& g) {
    QPoint const center = g.center();
    for (QScreen* candidate : QGuiApplication::screens()) {
        if (candidate && candidate->geometry().contains(center)) return candidate;
    }
    if (window && window->screen()) return window->screen();
    return QGuiApplication::primaryScreen();
}

static void ApplyPendingEdgeSnap(std::shared_ptr<Win> const& win) {
    if (!win || win->closed || win->parked || win->restoringFrame || !win->window || win->attachedHost) return;
    if (!win->snapToEdgesActive || !win->Def().borderless) return;
    if (IsWaylandPlatform()) return;
    if (win->window->windowStates() & (Qt::WindowFullScreen | Qt::WindowMaximized)) return;
    // Do not fight an active X11 WM drag: wait briefly until the primary button is released,
    // capped at ~30s so a stale X11 button state never polls forever.
    if ((QGuiApplication::mouseButtons() & Qt::LeftButton) != 0) {
        if (win->snapDeferCount < 500 && win->snapSettleTimer) {
            ++win->snapDeferCount;
            win->snapSettleTimer->start(60);
        } else {
            win->snapDeferCount = 0;
        }
        return;
    }
    win->snapDeferCount = 0;
    if ((QGuiApplication::keyboardModifiers() & Qt::AltModifier) != 0) return;

    QRect const g = win->window->geometry();
    if (g.width() <= 0 || g.height() <= 0) return;
    QScreen* screen = ScreenForWindowRect(win->window.data(), g);
    if (!screen) return;

    constexpr int kThresh = 14;
    QRect const avail = screen->availableGeometry();
    QRect const full = screen->geometry();
    auto snapAxis = [](int val, int const* targets, size_t n) {
        int best = val;
        int bestDist = kThresh + 1;
        for (size_t i = 0; i < n; ++i) {
            int d = std::abs(val - targets[i]);
            if (d < bestDist) {
                bestDist = d;
                best = targets[i];
            }
        }
        return best;
    };
    int const xs[4] = {avail.left(), full.left(), avail.right() - g.width() + 1, full.right() - g.width() + 1};
    int const ys[4] = {avail.top(), full.top(), avail.bottom() - g.height() + 1, full.bottom() - g.height() + 1};
    int nx = snapAxis(g.x(), xs, 4);
    int ny = snapAxis(g.y(), ys, 4);
    if (nx != g.x() || ny != g.y()) {
        win->snapHasLastTarget = true;
        win->snapLastTarget = QPoint(nx, ny);
        win->snapSuppressUntilMs = QDateTime::currentMSecsSinceEpoch() + 250;
        win->window->setPosition(nx, ny);
        RepositionAttached(*win);
    }
}

static void ScheduleEdgeSnap(std::shared_ptr<Win> const& win) {
    if (!win || win->closed || win->parked || win->restoringFrame || !win->window || win->attachedHost) return;
    if (!win->snapToEdgesActive || !win->Def().borderless) return;
    if (IsWaylandPlatform()) return;
    if (win->window->windowStates() & (Qt::WindowFullScreen | Qt::WindowMaximized)) return;

    qint64 const nowMs = QDateTime::currentMSecsSinceEpoch();
    if (win->snapHasLastTarget && nowMs <= win->snapSuppressUntilMs) {
        QPoint const pos = win->window->position();
        if (pos == win->snapLastTarget) return;
    }

    if (!win->snapSettleTimer) {
        win->snapSettleTimer = new QTimer(win->window.data());
        win->snapSettleTimer->setSingleShot(true);
        std::weak_ptr<Win> weakWin(win);
        QObject::connect(win->snapSettleTimer, &QTimer::timeout, win->window.data(), [weakWin] {
            if (auto w = weakWin.lock()) ApplyPendingEdgeSnap(w);
        });
    }
    win->snapDeferCount = 0;
    win->snapSettleTimer->start(80);
}

static void RepositionAttached(Win& host) {
    if (!host.window) return;
    QRect hg = host.window->geometry();
    for (auto const& child : host.attachedChildren) {
        if (!child || !child->window || child->closed) continue;
        auto const& def = child->Def();
        int inset = static_cast<int>(std::lround(def.attachInset));
        int gap = static_cast<int>(std::lround(def.attachGap));
        int cw = std::max(40, hg.width() - inset * 2);
        int ch = child->targetHeight > 0.5 ? static_cast<int>(std::lround(child->targetHeight))
                                           : static_cast<int>(std::lround(def.height.value_or(48.0)));
        int cx = hg.x() + inset;
        int cy = (def.attachEdge == 1) ? (hg.y() - gap - ch) : (hg.y() + hg.height() + gap);
        child->window->setGeometry(cx, cy, cw, ch);
    }
}

void Show(Win& win) {
    if (!win.window) return;
    if (win.window->windowStates() & Qt::WindowMinimized) {
        win.window->showNormal();
    } else {
        win.window->show();
    }
    if (!win.Def().noActivate) {
        win.window->raise();
        win.window->requestActivate();
    }
    win.ScheduleReport();
}

static void FinishClose(std::shared_ptr<Win> const& win, bool forceDestroy = false);

static void DestroyParkedPool() {
    auto parked = std::move(parkedPool);
    parkedPool.clear();
    for (auto const& w : parked) {
        FinishClose(w, true);
    }
}

static void FinishClose(std::shared_ptr<Win> const& win, bool forceDestroy) {
    if (!win || win->closed) return;
    bool wasParked = win->parked;

    // Warm-reuse eligible auxiliary windows: hide, report closed to engine,
    // trim GPU surface after 300ms, and keep QML/item tree warm for instant reopen.
    if (!forceDestroy && !wasParked && IsReusableAuxiliary(*win) && win->window) {
        SavePersistedFrame(*win);
        win->pending.Set(std::nullopt);
        if (Host::handle && !win->attachedHost) {
            bern_window_closed(Host::handle, static_cast<uint32_t>(win->kind), win->generation);
        }
        std::erase_if(all, [&](std::shared_ptr<Win> const& item) { return item.get() == win.get(); });
        if (win->snapSettleTimer) win->snapSettleTimer->stop();
        win->parked = true;
        win->focused = false;
        win->allowClose = false;
        win->windowShown.Set(false);
        SyncKeepScreenOn(*win);
        if (win->root) {
            B::IsolateSubtreeVisibility({win->root.data()}, false, win.get());
        }
        win->window->hide();

        if (!win->surfaceTrimTimer) {
            win->surfaceTrimTimer = new QTimer(win->window.data());
            win->surfaceTrimTimer->setSingleShot(true);
            std::weak_ptr<Win> weakWin(win);
            QObject::connect(win->surfaceTrimTimer, &QTimer::timeout, win->window.data(), [weakWin] {
                auto w = weakWin.lock();
                if (!w || w->closed || !w->parked || !w->window) return;
                w->window->releaseResources();
                MemoryTrim::ScheduleIdleTrim(250);
            });
        }
        win->surfaceTrimTimer->start(kAuxSurfaceTrimMs);

        parkedPool.push_back(win);
        while (parkedPool.size() > kMaxParkedAuxWindows) {
            auto oldest = parkedPool.front();
            parkedPool.erase(parkedPool.begin());
            FinishClose(oldest, true);
        }
        return;
    }

    if (win->surfaceTrimTimer) {
        win->surfaceTrimTimer->stop();
    }
    if (win->snapSettleTimer) {
        win->snapSettleTimer->stop();
    }
    if (!wasParked) {
        SavePersistedFrame(*win);
    }
    win->closed = true;
    win->parked = false;
    win->allowClose = true;
    win->windowShown.Set(false);
    SyncKeepScreenOn(*win);
    for (auto const& ch : win->attachedChildren) {
        if (ch && !ch->closed) FinishClose(ch, true);
    }
    win->attachedChildren.clear();
    if (win->scope) win->scope->Dispose();
    if (win->menuBar) {
        win->menuBar->deleteLater();
        win->menuBar = nullptr;
    }
    if (!wasParked && Host::handle && !win->attachedHost) {
        bern_window_closed(Host::handle, static_cast<uint32_t>(win->kind), win->generation);
    }
    std::erase_if(all, [&](std::shared_ptr<Win> const& item) { return item.get() == win.get(); });
    std::erase_if(parkedPool, [&](std::shared_ptr<Win> const& item) { return item.get() == win.get(); });
    if (win->window) {
        win->window->close();
        win->window->deleteLater();
        win->window = nullptr;
    }
    if (app && win->Def().id == app->catalog.primary) {
        DestroyParkedPool();
        DeferredDispose::FlushAll();
    }
}

void ConfirmClose(std::shared_ptr<Win> const& win, std::string const& confirmation, uint32_t decision,
    std::function<void(std::optional<CloseResult> const&, std::optional<Failure> const&)> done);

CloseResult RequestClose(std::shared_ptr<Win> const& win, bool fromCommand) {
    if (!win || win->closed) return CloseResult{CloseResult::Closed, win ? win->id : std::string()};
    auto const& def = win->Def();
    CloseCheck check;
    if (def.close) {
        Ctx ctx;
        ctx.win = win.get();
        ctx.comp = def.id;
        check = Reactive::Untrack([&] { return def.close(ctx); });
    }

    if (!Host::handle || win->attachedHost) {
        if (!check.needsConfirmation) {
            FinishClose(win);
            return CloseResult{CloseResult::Closed, win->id};
        }
    }

    bool canSave = static_cast<bool>(check.save);
    auto reply = (Host::handle && !win->attachedHost)
                     ? Host::Take(bern_window_request_close(Host::handle, static_cast<uint32_t>(win->kind),
                           win->generation, check.needsConfirmation ? 1 : 0, canSave ? 1 : 0))
                     : Bytes{};

    if (!reply.empty()) {
        Reader r(reply);
        if (auto fail = Host::Status(reply, r)) {
            if (fromCommand) throw Fault{fail->code, fail->message};
            win->Fail(*fail);
            return CloseResult{CloseResult::Rejected, win->id, std::nullopt, 0, {}, std::nullopt, fail->message};
        }
        // Wire format from `bern_window_request_close`:
        // `0` -> close immediately; `1, text(confirmation), u64(draft_revision)` -> confirmation required.
        uint8_t step = r.U8();
        if (step == 0) {
            FinishClose(win);
            return CloseResult{CloseResult::Closed, win->id};
        }
        CloseResult res;
        res.outcome = CloseResult::ConfirmationRequired;
        res.window = win->id;
        res.confirmation = r.Text();
        res.draftRevision = r.U64();
        res.decisions = canSave ? std::vector<uint32_t>{0, 1, 2} : std::vector<uint32_t>{1, 2};
        res.message = Utf8(check.message);
        win->pending.Set(PendingClose{*res.confirmation, check.message, canSave, res.draftRevision});
        Snapshot::Schedule();
        if (!fromCommand) {
            // Show native Qt confirmation dialog and report the chosen decision back through `ConfirmClose`.
            QMessageBox box;
            box.setIcon(QMessageBox::Warning);
            box.setWindowTitle(Text::Tr(def.title));
            box.setText(check.message.isEmpty() ? Text::Tr("bern.close.save_detail") : check.message);
            auto* saveBtn = canSave ? box.addButton(QMessageBox::Save) : nullptr;
            auto* discardBtn = box.addButton(QMessageBox::Discard);
            box.addButton(QMessageBox::Cancel);
            box.exec();
            uint32_t decision = 2;  // Cancel
            if (saveBtn && box.clickedButton() == saveBtn) decision = 0;
            else if (discardBtn && box.clickedButton() == discardBtn) decision = 1;
            ConfirmClose(win, *res.confirmation, decision,
                [win](std::optional<CloseResult> const&, std::optional<Failure> const& fail) {
                    if (fail && win && !win->closed) win->Fail(*fail);
                });
        }
        return res;
    }

    FinishClose(win);
    return CloseResult{CloseResult::Closed, win->id};
}

void ContinueQuit();

void ConfirmClose(std::shared_ptr<Win> const& win, std::string const& confirmation, uint32_t decision,
    std::function<void(std::optional<CloseResult> const&, std::optional<Failure> const&)> done) {
    if (!win || win->closed) {
        quitPending = false;
        done(std::nullopt, Failure{"stale_window", "window already closed"});
        return;
    }
    auto current = win->pending.Peek();
    uint64_t revision = current ? current->draftRevision : 0;

    uint8_t step = (decision == 0) ? 1 : (decision == 1 ? 0 : 2);
    if (Host::handle && !win->attachedHost) {
        Writer writer;
        writer.Text(confirmation);
        writer.U32(decision);
        auto reply = Host::Take(bern_window_confirm_close(Host::handle, static_cast<uint32_t>(win->kind),
            win->generation, writer.bytes.data(), writer.bytes.size()));
        Reader r(reply);
        if (auto fail = Host::Status(reply, r)) {
            if (fail->code == "stale_confirmation" && current && current->id == confirmation) {
                win->pending.Set(std::nullopt);
            }
            quitPending = false;
            done(std::nullopt, *fail);
            return;
        }
        step = r.U8();
    } else if (!current || current->id != confirmation) {
        quitPending = false;
        done(std::nullopt, Failure{"stale_confirmation", "confirmation token mismatch"});
        return;
    }

    win->pending.Set(std::nullopt);
    Snapshot::Schedule();
    CloseResult res;
    res.window = win->id;
    res.draftRevision = revision;

    if (step == 0) {
        FinishClose(win);
        res.outcome = CloseResult::Closed;
        done(res, std::nullopt);
        if (quitPending) QTimer::singleShot(0, qApp, [] { ContinueQuit(); });
        return;
    }
    if (step == 1) {
        auto const& def = win->Def();
        Ctx ctx;
        ctx.win = win.get();
        ctx.comp = def.id;
        auto check = def.close ? Reactive::Untrack([&] { return def.close(ctx); }) : CloseCheck{};
        if (!check.save) {
            quitPending = false;
            done(std::nullopt, Failure{"invalid_params", "no save command"});
            return;
        }
        check.save(ctx, [win, res, done](std::optional<Failure> const& fail) mutable {
            if (fail) {
                quitPending = false;
                res.outcome = CloseResult::Rejected;
                res.reason = "save_failed: " + fail->code + ": " + fail->message;
                done(res, std::nullopt);
            } else {
                FinishClose(win);
                res.outcome = CloseResult::Closed;
                done(res, std::nullopt);
                if (quitPending) QTimer::singleShot(0, qApp, [] { ContinueQuit(); });
            }
        });
        return;
    }
    quitPending = false;
    res.outcome = CloseResult::Rejected;
    res.reason = "cancelled";
    done(res, std::nullopt);
}

void ContinueQuit() {
    while (quitPending) {
        std::shared_ptr<Win> target;
        for (auto const& candidate : all) {
            if (!candidate || candidate->closed || candidate->allowClose || candidate->attachedHost) continue;
            if (candidate->pending.Peek().has_value()) {
                target = candidate;
                break;
            }
            auto const& def = candidate->Def();
            if (def.close) {
                Ctx ctx;
                ctx.win = candidate.get();
                ctx.comp = def.id;
                auto check = Reactive::Untrack([&] { return def.close(ctx); });
                if (check.needsConfirmation) {
                    target = candidate;
                    break;
                }
            }
        }
        if (!target) {
            quitPending = false;
            QCoreApplication::quit();
            return;
        }
        if (target->window) {
            if (!target->window->isVisible()) target->window->show();
            target->window->raise();
            target->window->requestActivate();
        }
        if (target->pending.Peek().has_value()) {
            return;
        }
        auto res = RequestClose(target, false);
        if (res.outcome == CloseResult::ConfirmationRequired) {
            return;
        }
        if (res.outcome == CloseResult::Rejected) {
            quitPending = false;
            return;
        }
    }
}

void RequestQuit() {
    if (quitPending) {
        for (auto const& candidate : all) {
            if (candidate && candidate->pending.Peek().has_value() && candidate->window) {
                candidate->window->raise();
                candidate->window->requestActivate();
                break;
            }
        }
        return;
    }
    quitPending = true;
    ContinueQuit();
}

std::string Open(std::string const& kindId, std::string const& key, Win* attachedTo = nullptr) {
    int kindIdx = -1;
    WindowDef const* def = FindDef(kindId, kindIdx);
    if (!def) throw Fault{"target_not_found", "unknown window kind `" + kindId + "`"};

    if (!def->multi && !attachedTo) {
        for (auto const& existing : all) {
            if (existing->kind == kindIdx) {
                if (!def->overlay.empty()) {
                    PlaceBesideOverlay(*existing);
                }
                Show(*existing);
                return existing->id;
            }
        }
    } else if (!attachedTo && !key.empty()) {
        for (auto const& existing : all) {
            if (existing->kind == kindIdx && existing->key == key) {
                Show(*existing);
                return existing->id;
            }
        }
    }

    // Warm-reuse a parked auxiliary window if available (zero QML/QQuickWindow cold start).
    if (!attachedTo && !def->multi) {
        for (auto it = parkedPool.begin(); it != parkedPool.end(); ++it) {
            auto& cached = *it;
            if (cached && !cached->closed && cached->kind == kindIdx && cached->key == key && cached->window) {
                auto win = cached;
                parkedPool.erase(it);
                if (win->surfaceTrimTimer) win->surfaceTrimTimer->stop();

                if (Host::handle) {
                    Bytes reply = key.empty()
                                      ? Host::Take(bern_window_opened(Host::handle, static_cast<uint32_t>(kindIdx)))
                                      : Host::Take(bern_window_opened_keyed(Host::handle, static_cast<uint32_t>(kindIdx),
                                            reinterpret_cast<uint8_t const*>(key.data()), key.size()));
                    Reader r(reply);
                    if (auto fail = Host::Status(reply, r)) {
                        parkedPool.push_back(win);
                        throw Fault{fail->code, fail->message};
                    }
                    win->generation = r.U64();
                    win->id = r.Text();
                    uint32_t slotCount = r.AtEnd() ? 0 : r.U32();
                    Reactive::Batch([&] {
                        for (uint32_t i = 0; i < slotCount; ++i) {
                            int sessIdx = static_cast<int>(r.U32());
                            if (sessIdx < 0 || static_cast<size_t>(sessIdx) >= app->catalog.sessions.size()) break;
                            auto const& sdef = app->catalog.sessions[static_cast<size_t>(sessIdx)];
                            auto& vec = win->cells[sessIdx];
                            if (vec.size() < sdef.fields.size()) vec.resize(sdef.fields.size());
                            for (size_t fi = 0; fi < sdef.fields.size(); ++fi) {
                                Value initial = r.AtEnd() ? Value::Unit() : Codec::Decode(sdef.fields[fi].second, app->catalog.types, r);
                                vec[fi].Set(std::move(initial));
                            }
                        }
                    });
                }

                win->parked = false;
                win->allowClose = false;
                all.push_back(win);
                win->windowShown.Set(true);
                if (win->root) {
                    B::IsolateSubtreeVisibility({win->root.data()}, true, win.get());
                }
                RestorePersistedFrame(*win);
                Show(*win);
                Snapshot::Schedule();
                return win->id;
            }
        }
    }

    auto win = std::make_shared<Win>();
    win->kind = kindIdx;
    win->key = key;
    win->attachedHost = attachedTo;

    // Register with engine session runtime.
    if (Host::handle && !attachedTo) {
        Bytes reply = key.empty()
                          ? Host::Take(bern_window_opened(Host::handle, static_cast<uint32_t>(kindIdx)))
                          : Host::Take(bern_window_opened_keyed(Host::handle, static_cast<uint32_t>(kindIdx),
                                reinterpret_cast<uint8_t const*>(key.data()), key.size()));
        Reader r(reply);
        if (auto fail = Host::Status(reply, r)) {
            throw Fault{fail->code, fail->message};
        }
        win->generation = r.U64();
        win->id = r.Text();
        // Decode initial session draft fields (wire format: u32 slotCount, then per slot: u32 sessionIdx + fields).
        uint32_t slotCount = r.AtEnd() ? 0 : r.U32();
        for (uint32_t i = 0; i < slotCount; ++i) {
            int sessIdx = static_cast<int>(r.U32());
            if (sessIdx < 0 || static_cast<size_t>(sessIdx) >= app->catalog.sessions.size()) break;
            auto const& sdef = app->catalog.sessions[static_cast<size_t>(sessIdx)];
            auto& vec = win->cells[sessIdx];
            vec.reserve(sdef.fields.size());
            for (auto const& [_, ftype] : sdef.fields) {
                Value initial = r.AtEnd() ? Value::Unit() : Codec::Decode(ftype, app->catalog.types, r);
                vec.emplace_back(std::move(initial));
            }
        }
        for (int sessIdx : def->sessions) {
            if (!win->cells.contains(sessIdx) && sessIdx >= 0 && static_cast<size_t>(sessIdx) < app->catalog.sessions.size()) {
                auto const& sdef = app->catalog.sessions[static_cast<size_t>(sessIdx)];
                auto& vec = win->cells[sessIdx];
                for (size_t i = 0; i < sdef.fields.size(); ++i) vec.emplace_back(Value::Unit());
            }
        }
    } else {
        win->id = key.empty() ? def->id : (def->id + "#" + key);
        for (int sessIdx : def->sessions) {
            auto const& sdef = app->catalog.sessions[static_cast<size_t>(sessIdx)];
            auto& vec = win->cells[sessIdx];
            for (size_t i = 0; i < sdef.fields.size(); ++i) vec.emplace_back(Value::Unit());
        }
    }

    // Create native QQuickWindow from `qrc:/Bern/BernWindow.qml`.
    static constexpr char const* kFallbackWinQml = R"QML(
import QtQuick
import QtQuick.Window
Window {
    visible: false
    property bool frameless: false
    property bool resizable: true
    readonly property alias contentHost: content
    Item { id: content; anchors.fill: parent }
}
)QML";

    QObject* winObj = CreateQmlObject("qrc:/Bern/BernWindow.qml", kFallbackWinQml);
    auto* qwin = qobject_cast<QQuickWindow*>(winObj);
    if (!qwin) {
        delete winObj;
        throw Fault{"platform_error", "failed to create QQuickWindow"};
    }
    win->window = qwin;

    bool isWayland = QGuiApplication::platformName().contains(QStringLiteral("wayland"), Qt::CaseInsensitive);
    bool usesUnifiedChrome = !attachedTo && !def->borderless && def->unified && !def->dialog && !def->utility;
    Qt::WindowFlags flags = qwin->flags();
    if (def->borderless || usesUnifiedChrome) flags |= Qt::FramelessWindowHint;
    if (def->dialog) flags |= Qt::Dialog;
    if (def->utility) {
        // On Wayland, `Qt::Tool` and `Qt::WindowDoesNotAcceptFocus` interfere
        // with compositor-driven `xdg_toplevel.move`; keep a standard
        // frameless toplevel and anchor stacking via `transientParent` instead.
        if (!isWayland) flags |= Qt::Tool;
        if (!def->alwaysOnTop && !isWayland) flags |= Qt::WindowStaysOnTopHint;
    }
    if (def->noActivate && !(isWayland && def->utility)) flags |= Qt::WindowDoesNotAcceptFocus;
    if (def->passThrough) flags |= Qt::WindowTransparentForInput;
    if (def->skipTaskbar && !isWayland) flags |= Qt::Tool;
    qwin->setFlags(flags);
    win->alwaysOnTopActive = (flags & Qt::WindowStaysOnTopHint) != 0;

    // Anchor modal dialogs and static utility windows above the primary window.
    if ((def->dialog || (def->utility && !def->alwaysOnTop)) && !attachedTo && app) {
        for (auto const& cand : all) {
            if (cand && !cand->closed && cand->window && cand->Def().id == app->catalog.primary) {
                qwin->setTransientParent(cand->window);
                if (def->dialog) qwin->setModality(Qt::WindowModal);
                break;
            }
        }
    }

    qwin->setProperty("frameless", def->borderless || usesUnifiedChrome);
    qwin->setProperty("showFramelessBorder", usesUnifiedChrome);
    qwin->setProperty("resizable", def->resizable != 3);
    qwin->setIcon(LoadAppIcon());

    double initW = def->width.value_or(960.0);
    double initH = def->height.value_or(640.0);
    qwin->resize(static_cast<int>(std::lround(initW)), static_cast<int>(std::lround(initH)));
    if (def->minWidth) qwin->setMinimumWidth(static_cast<int>(std::lround(*def->minWidth)));
    if (def->minHeight) qwin->setMinimumHeight(static_cast<int>(std::lround(*def->minHeight)));
    if (def->maxWidth) qwin->setMaximumWidth(static_cast<int>(std::lround(*def->maxWidth)));
    if (def->maxHeight) qwin->setMaximumHeight(static_cast<int>(std::lround(*def->maxHeight)));
    if (def->resizable == 3) {
        qwin->setMinimumSize(qwin->size());
        qwin->setMaximumSize(qwin->size());
    }

    RestorePersistedFrame(*win);
    win->width = qwin->width();
    win->size.Set(LayoutSizeForWidth(win->width));
    win->isShort.Set(qwin->height() < (app && app->catalog.compactBelow ? *app->catalog.compactBelow : 520.0));
    bool hasTouch = false;
    for (QInputDevice const* dev : QInputDevice::devices()) {
        if (dev && dev->type() == QInputDevice::DeviceType::TouchScreen) {
            hasTouch = true;
            break;
        }
    }
    win->touch.Set(hasTouch);

    QQuickItem* contentHost = qobject_cast<QQuickItem*>(qwin->property("contentHost").value<QObject*>());
    if (!contentHost) contentHost = qwin->contentItem();
    win->overlay = qobject_cast<QQuickItem*>(qwin->property("overlayHost").value<QObject*>());
    win->modalLayer = qobject_cast<QQuickItem*>(qwin->property("modalHost").value<QObject*>());
    win->toastLayer = qobject_cast<QQuickItem*>(qwin->property("toastHost").value<QObject*>());

    auto* root = new BernBoxItem(BoxMode::Layers, contentHost);
    root->fillWidth = true;
    root->fillHeight = true;
    root->isWindowRoot = true;
    win->root = root;

    auto* hostCol = new BernBoxItem(BoxMode::Column);
    hostCol->fillWidth = true;
    hostCol->fillHeight = true;
    hostCol->gap = 0.0;
    win->host = hostCol;
    Parent::Of(root).Add(hostCol);

    auto* holder = new BernBoxItem(BoxMode::Layers);
    holder->fillWidth = true;
    holder->fillHeight = true;
    win->holder = holder;

    // Sync root size to window dimensions.
    QPointer<BernBoxItem> weakRoot(root);
    std::weak_ptr<Win> weakWin(win);
    auto syncRootSize = [weakRoot, weakWin, qwin] {
        if (!weakRoot || !qwin) return;
        weakRoot->setWidth(qwin->width());
        weakRoot->setHeight(qwin->height());
        if (auto w = weakWin.lock()) {
            w->width = qwin->width();
            w->size.Set(LayoutSizeForWidth(w->width));
            double shortThresh = (app && app->catalog.compactBelow) ? *app->catalog.compactBelow : 520.0;
            w->isShort.Set(qwin->height() < shortThresh);
            RepositionAttached(*w);
            w->ScheduleReport();
        }
    };
    QObject::connect(qwin, &QQuickWindow::widthChanged, qwin, syncRootSize);
    QObject::connect(qwin, &QQuickWindow::heightChanged, qwin, syncRootSize);
    QObject::connect(qwin, &QQuickWindow::xChanged, qwin, [weakWin] {
        if (auto w = weakWin.lock()) {
            ScheduleEdgeSnap(w);
            RepositionAttached(*w);
            w->ScheduleReport();
        }
    });
    QObject::connect(qwin, &QQuickWindow::yChanged, qwin, [weakWin] {
        if (auto w = weakWin.lock()) {
            ScheduleEdgeSnap(w);
            RepositionAttached(*w);
            w->ScheduleReport();
        }
    });
    QObject::connect(qwin, &QQuickWindow::activeChanged, qwin, [weakWin, qwin] {
        if (auto w = weakWin.lock()) {
            w->focused = qwin->isActive();
            if (!w->focused) {
                auto cbs = w->onDeactivate;
                for (auto const& cb : cbs) if (cb && *cb) (*cb)();
            }
            SyncKeepScreenOn(*w);
            w->ScheduleReport();
        }
    });
    QObject::connect(qwin, &QQuickWindow::visibleChanged, qwin, [weakWin](bool) {
        if (auto w = weakWin.lock()) {
            SyncKeepScreenOn(*w);
            w->ScheduleReport();
        }
    });
    QObject::connect(qwin, &QQuickWindow::windowStateChanged, qwin, [weakWin](Qt::WindowState st) {
        if (auto w = weakWin.lock()) {
            w->fullscreen.Set((st & Qt::WindowFullScreen) != 0);
            w->maximized.Set((st & Qt::WindowMaximized) != 0);
            SyncKeepScreenOn(*w);
            w->ScheduleReport();
        }
    });

    // Event filter for close interception, global shortcuts, hover, and idle reset.
    auto* winFilter = new BernInteractionFilter(qwin);
    winFilter->handler = [weakWin](QObject*, QEvent* ev) -> bool {
        auto w = weakWin.lock();
        if (!w || w->closed) return false;
        if (ev->type() == QEvent::Close) {
            if (w->allowClose || w->attachedHost) return false;
            ev->ignore();
            try {
                RequestClose(w, false);
            } catch (Fault const& f) {
                w->Fail(Failure{f.code, f.message});
            } catch (DecodeError const& e) {
                w->Fail(Failure{"protocol_error", e.what()});
            }
            return true;
        }
        if (ev->type() == QEvent::Enter) {
            if (w->hoverLeaveTimer) w->hoverLeaveTimer->stop();
            w->hovered.Set(true);
        } else if (ev->type() == QEvent::Leave) {
            double delay = w->Def().hoverLeaveDelay.value_or(0.0);
            if (delay > 0.0 && w->hoverLeaveTimer) {
                w->hoverLeaveTimer->start(static_cast<int>(std::lround(delay * 1000.0)));
            } else {
                w->hovered.Set(false);
            }
        }
        if (ev->type() == QEvent::TouchBegin) {
            w->touch.Set(true);
            if (w->idleRest) w->idleRest();
        }
        if (ev->type() == QEvent::MouseMove || ev->type() == QEvent::MouseButtonPress || ev->type() == QEvent::Wheel) {
            if (w->idleRest) w->idleRest();
        }
        if (ev->type() == QEvent::KeyPress) {
            auto* ke = static_cast<QKeyEvent*>(ev);
            if (w->recordingShortcut) return false;
            Qt::KeyboardModifiers mods = ke->modifiers() & (Qt::ControlModifier | Qt::ShiftModifier | Qt::AltModifier | Qt::MetaModifier);
            bool hasCommandMod = (mods & (Qt::ControlModifier | Qt::AltModifier | Qt::MetaModifier)) != 0;
            bool plainEscape = mods == Qt::NoModifier && ke->key() == Qt::Key_Escape;
            bool standardTextEdit = (mods == Qt::ControlModifier || mods == Qt::MetaModifier) &&
                (ke->key() == Qt::Key_X || ke->key() == Qt::Key_C || ke->key() == Qt::Key_V || ke->key() == Qt::Key_A);
            QQuickItem* focused = w->window ? w->window->activeFocusItem() : nullptr;
            bool inTextInput = focused && (focused->inherits("QQuickTextInput") || focused->inherits("QQuickTextEdit"));
            bool imeComposing = inTextInput && !focused->property("preeditText").toString().isEmpty();
            if (plainEscape && HasOpenEscapePopup(w->window)) {
                if (w->idleRest) w->idleRest();
                return false;
            }
            if (inTextInput && (((!hasCommandMod || standardTextEdit) && !plainEscape) || (plainEscape && imeComposing))) {
                if (w->idleRest) w->idleRest();
                return false;
            }
            QKeyCombination combo(mods, static_cast<Qt::Key>(ke->key()));
            QKeySequence pressed(combo);
            bool quiet = false;
            for (auto it = w->shortcuts.rbegin(); it != w->shortcuts.rend(); ++it) {
                auto const& reg = *it;
                if (!reg || reg->seq.isEmpty() || reg->seq != pressed) continue;
                if (reg->enabled && !Reactive::Untrack([&] { return reg->enabled(); })) continue;
                quiet = reg->quiet;
                if (!ke->isAutoRepeat()) {
                    if (reg->hold) {
                        Field holdField = *reg->hold;
                        std::weak_ptr<Win::ShortcutReg> weakReg = reg;
                        if (reg->holdTimer) {
                            reg->holdTimer->stop();
                            reg->holdTimer->deleteLater();
                        }
                        auto* timer = new QTimer(w->window.data());
                        timer->setSingleShot(true);
                        int ms = std::max(0, static_cast<int>(std::lround(reg->holdAfter * 1000.0)));
                        reg->holdTimer = timer;
                        QObject::connect(timer, &QTimer::timeout, w->window.data(), [weakWin, weakReg, holdField] {
                            auto win = weakWin.lock();
                            auto r = weakReg.lock();
                            if (!win || win->closed || !r) return;
                            r->holding = true;
                            win->Write(holdField, Value::Bool(true));
                        });
                        if (ms == 0) {
                            reg->holding = true;
                            w->Write(holdField, Value::Bool(true));
                        } else {
                            timer->start(ms);
                        }
                    } else if (reg->trigger) {
                        reg->trigger();
                    }
                }
                if (!quiet && w->idleRest) w->idleRest();
                return true;
            }
            if (!quiet && w->idleRest) w->idleRest();
        } else if (ev->type() == QEvent::KeyRelease) {
            auto* ke = static_cast<QKeyEvent*>(ev);
            if (!ke->isAutoRepeat()) {
                for (auto const& reg : w->shortcuts) {
                    if (!reg || !reg->hold) continue;
                    if (!reg->holding && !reg->holdTimer) continue;
                    QKeyCombination regCombo = reg->seq.isEmpty() ? QKeyCombination() : reg->seq[0];
                    if (static_cast<int>(regCombo.key()) != ke->key()) continue;
                    bool wasHolding = reg->holding;
                    if (reg->holdTimer) {
                        reg->holdTimer->stop();
                        reg->holdTimer->deleteLater();
                        reg->holdTimer = nullptr;
                    }
                    reg->holding = false;
                    if (wasHolding) {
                        w->Write(*reg->hold, Value::Bool(false));
                    } else if (reg->trigger) {
                        reg->trigger();
                    }
                    return true;
                }
            }
        }
        return false;
    };
    qwin->installEventFilter(winFilter);

    if (def->hoverLeaveDelay) {
        win->hoverLeaveTimer = new QTimer(qwin);
        win->hoverLeaveTimer->setSingleShot(true);
        QObject::connect(win->hoverLeaveTimer, &QTimer::timeout, qwin, [weakWin] {
            if (auto w = weakWin.lock()) w->hovered.Set(false);
        });
    }

    // Idle detection (`idle_after` / `idle_enabled`).
    if (def->idleAfter && *def->idleAfter > 0.0) {
        auto* timer = new QTimer(qwin);
        timer->setSingleShot(true);
        timer->setInterval(static_cast<int>(std::lround(*def->idleAfter * 1000.0)));
        win->idleTimer = timer;
        QObject::connect(timer, &QTimer::timeout, qwin, [weakWin] {
            if (auto w = weakWin.lock()) w->idle.Set(true);
        });
        win->idleRest = [weakWin] {
            auto w = weakWin.lock();
            if (!w || !w->idleTimer) return;
            w->idle.Set(false);
            if (w->Def().idleEnabled) {
                Ctx c;
                c.win = w.get();
                if (!Reactive::Untrack([&] { return w->Def().idleEnabled(c); })) {
                    w->idleTimer->stop();
                    return;
                }
            }
            w->idleTimer->start();
        };
    }

    if (!attachedTo) all.push_back(win);
    else attachedTo->attachedChildren.push_back(win);

    // Build window UI tree inside `win->scope`.
    win->scope->Run([&] {
        Ctx rootCtx;
        rootCtx.win = win.get();
        rootCtx.comp = def->id;
        rootCtx = rootCtx.WithShown(win->windowShown);

        auto page = std::make_shared<Page>();
        page->win = win.get();
        rootCtx.page = page;

        // Reactive window title, appearance, palette, accent, font_family, always_on_top, immersive.
        Reactive::Run([weakWin, rootCtx] {
            auto w = weakWin.lock();
            if (!w || !w->window) return;
            auto const& d = w->Def();
            w->window->setTitle(Text::Tr(d.title));

            bool themeChanged = false;
            if (d.palette) {
                std::string nextPal = d.palette(rootCtx);
                if (w->paletteJson != nextPal) {
                    w->paletteJson = std::move(nextPal);
                    UpdatePaletteCache(w.get());
                    themeChanged = true;
                }
            }
            if (d.dynamicColor) {
                bool nextActive = d.dynamicColor(rootCtx);
                if (!w->dynamicColorBound || w->dynamicColorActive != nextActive) {
                    w->dynamicColorBound = true;
                    w->dynamicColorActive = nextActive;
                    themeChanged = true;
                }
            }
            if (d.accent) {
                int nextAcc = d.accent(rootCtx);
                if (w->accentIndex != nextAcc) {
                    w->accentIndex = nextAcc;
                    themeChanged = true;
                }
            }
            std::string nextAppearance;
            if (d.windowAppearance) {
                nextAppearance = R::AsText(d.windowAppearance(rootCtx));
            } else if (d.appearance) {
                char const* mode = d.appearance(rootCtx);
                nextAppearance = mode ? std::string(mode) : std::string();
            }
            if (w->appearanceMode != nextAppearance) {
                w->appearanceMode = std::move(nextAppearance);
                themeChanged = true;
            }
            if (themeChanged) {
                B::themeTick.Set(B::themeTick.Peek() + 1);
            }
            bool dark = B::IsDark(w.get());
            w->window->setProperty("bernDark", dark);
            B::SyncApplicationPalette(w.get(), dark);
            w->window->setColor(B::ColorOf(w.get(), dark, B::Paint("surface.canvas")));
            w->window->setProperty("framelessBorderColor", B::ColorOf(w.get(), dark, B::Paint("control.border")));

            if (d.fontFamily) {
                QString ff = d.fontFamily(rootCtx);
                B::hasGlobalFontFamily = !ff.isEmpty();
                B::globalFontFamily.Set(ff);
            }
            if (d.icon) {
                QString ic = Wide(d.icon(rootCtx));
                if (ic != w->iconFile) {
                    w->iconFile = ic;
                    w->window->setIcon(LoadAppIcon(ic));
                    StatusArea::SetAppIcon(ic);
                }
            }
            if (d.alwaysOnTop) {
                bool onTop = R::Truthy(d.alwaysOnTop(rootCtx));
                if (onTop != w->alwaysOnTopActive) {
                    w->alwaysOnTopActive = onTop;
                    bool onWayland = QGuiApplication::platformName().contains(QStringLiteral("wayland"), Qt::CaseInsensitive);
                    if (!onWayland) {
                        w->window->setFlag(Qt::WindowStaysOnTopHint, onTop);
                    } else if (d.utility && app) {
                        QWindow* primaryWin = nullptr;
                        if (onTop) {
                            for (auto const& cand : all) {
                                if (cand && cand.get() != w.get() && !cand->closed && cand->window &&
                                    cand->Def().id == app->catalog.primary) {
                                    primaryWin = cand->window;
                                    break;
                                }
                            }
                        }
                        w->window->setTransientParent(primaryWin);
                    }
                }
            }
            if (d.hideOnDeactivate) {
                w->hideOnDeactivateActive = d.hideOnDeactivate(rootCtx);
            }
            if (d.snapToEdges) {
                bool wantSnap = d.snapToEdges(rootCtx);
                w->snapToEdgesActive = wantSnap;
                if (!wantSnap) {
                    w->snapDeferCount = 0;
                    if (w->snapSettleTimer) w->snapSettleTimer->stop();
                }
            }
            if (d.immersive) {
                w->immersive.Set(d.immersive(rootCtx));
            }
            if (d.dynamicHeight) {
                double h = R::AsDouble(d.dynamicHeight(rootCtx));
                if (h > 16.0 && std::abs(w->targetHeight - h) >= 0.5) {
                    w->targetHeight = h;
                    w->window->resize(w->window->width(), static_cast<int>(std::lround(h)));
                }
            }
        });

        if (def->keepScreenOn) {
            Reactive::Run([weakWin, rootCtx] {
                auto w = weakWin.lock();
                if (!w || !w->window) return;
                bool on = w->Def().keepScreenOn(rootCtx);
                w->keepScreenOnRequested = on;
                SyncKeepScreenOn(*w);
            });
            Reactive::OnCleanup([weakWin] {
                if (auto w = weakWin.lock()) {
                    w->keepScreenOnRequested = false;
                    ReleaseKeepScreenOn(*w);
                }
            });
        }

        // Native menu bar if declared on WindowSet (primary standard window only).
        bool hasMenuBar = app && app->menuBar && def->id == app->catalog.primary &&
            !def->dialog && !def->settings && !def->utility && !def->borderless && !attachedTo;
        if (hasMenuBar) {
            MenuBarArea::Mount(*win, usesUnifiedChrome);
        }

        // Standard page header when not borderless. If `chrome: unified` has no
        // MenuBar, the header hosts the frameless drag region and caption buttons.
        if (!def->borderless && !attachedTo) {
            QQuickItem* hdr = B::Header(page, [titleKey = def->title] { return Text::Tr(titleKey); },
                true, win.get(), usesUnifiedChrome && !hasMenuBar);
            win->header = hdr;
            if (hdr) Parent::Of(hostCol).Add(hdr);
        }

        Parent::Of(hostCol).Add(holder);
        if (def->render) {
            def->render(Parent::Window(holder), rootCtx);
        }

        // Open attached child strip windows declared for this host.
        if (app && !attachedTo) {
            for (auto const& other : app->windows) {
                if (other.attachTo == def->id) {
                    Open(other.id, key, win.get());
                }
            }
        }
    });

    syncRootSize();
    if (!attachedTo) {
        if (!def->overlay.empty()) {
            PlaceBesideOverlay(*win);
        }
        Show(*win);
    } else if (def->shown) {
        Ctx c;
        c.win = win.get();
        Reactive::Run([weakWin, c, shown = def->shown] {
            auto w = weakWin.lock();
            if (!w || !w->window) return;
            bool vis = R::Truthy(shown(c));
            w->attachedShown = vis;
            if (vis) {
                if (w->attachedHost) RepositionAttached(*w->attachedHost);
                w->window->show();
            } else {
                w->window->hide();
            }
        });
    }
    Snapshot::Schedule();
    return win->id;
}

void Activate(std::string const& kindId, std::string const& key) {
    auto w = NamedOrKeyed(kindId, key);
    Show(*w);
}

void Close(std::string const& kindId, std::string const& key) {
    auto w = NamedOrKeyed(kindId, key);
    RequestClose(w, false);
}

void ToggleFullscreen(std::string const& kindId, std::string const& key) {
    for (auto const& w : all) {
        if (w->Def().id == kindId && (key.empty() || w->key == key)) {
            if (!w->window) return;
            if (w->window->windowStates() & Qt::WindowFullScreen) {
                if (w->wasMaximizedBeforeFullscreen) {
                    w->wasMaximizedBeforeFullscreen = false;
                    w->window->showMaximized();
                } else {
                    w->window->showNormal();
                }
            } else {
                w->wasMaximizedBeforeFullscreen = (w->window->windowStates() & Qt::WindowMaximized) != 0;
                w->window->showFullScreen();
            }
            w->ScheduleReport();
            return;
        }
    }
}

void Minimize(Win& win, Complete done) {
    win.Perform([&] { if (win.window) win.window->showMinimized(); },
        [](Facts const& f) { return f.visibility == 1; }, std::move(done));
}

void Restore(Win& win, Complete done) {
    win.Perform([&] { if (win.window) win.window->showNormal(); },
        [](Facts const& f) { return f.visibility == 0 && f.size == 0; }, std::move(done));
}

void Maximize(Win& win, Complete done) {
    win.Perform([&] { if (win.window) win.window->showMaximized(); },
        [](Facts const& f) { return f.size == 1; }, std::move(done));
}

void Move(Win& win, double x, double y, Complete done) {
    win.Perform([&] {
        if (win.window) win.window->setPosition(static_cast<int>(std::lround(x)), static_cast<int>(std::lround(y)));
    }, nullptr, std::move(done));
}

void Resize(Win& win, double w, double h, Complete done) {
    win.Perform([&] {
        if (win.window) win.window->resize(static_cast<int>(std::lround(w)), static_cast<int>(std::lround(h)));
    }, nullptr, std::move(done));
}

void ScreenshotAsync(Win& win, std::function<void(Value const&)> ok,
    std::function<void(std::string const&, std::string const&)> fail) {
    if (!win.window) {
        fail("target_unavailable", "window has no surface");
        return;
    }
    QImage img = win.window->grabWindow();
    if (img.isNull()) {
        fail("platform_error", "grabWindow returned empty image");
        return;
    }
    QByteArray png;
    QBuffer buf(&png);
    buf.open(QIODevice::WriteOnly);
    img.save(&buf, "PNG");
    std::string b64 = Utf8(QString::fromLatin1(png.toBase64()));
    ok(Value::Record({
        Value::Text(win.id),
        Value::Int(img.width()),
        Value::Int(img.height()),
        Value::Float(win.Scale()),
        Value::Text("image/png"),
        Value::None(),
        Value::Some(Value::Text(b64)),
    }));
}

}  // namespace WindowManager

namespace WindowOps {
void ToggleFullscreen(Ctx const&, std::string const& kind, std::string const& key) {
    WindowManager::ToggleFullscreen(kind, key);
}
void Open(Ctx const& ctx, std::string const& kind, std::string const& key) {
    try { WindowManager::Open(kind, key); }
    catch (Fault const& f) { if (ctx.win) ctx.win->Fail(Failure{f.code, f.message}); }
}
void Activate(Ctx const& ctx, std::string const& kind, std::string const& key) {
    try { WindowManager::Activate(kind, key); }
    catch (Fault const& f) { if (ctx.win) ctx.win->Fail(Failure{f.code, f.message}); }
}
void Close(Ctx const& ctx, std::string const& kind, std::string const& key) {
    try { WindowManager::Close(kind, key); }
    catch (Fault const& f) { if (ctx.win) ctx.win->Fail(Failure{f.code, f.message}); }
    catch (DecodeError const& e) { if (ctx.win) ctx.win->Fail(Failure{"protocol_error", e.what()}); }
}
}  // namespace WindowOps

// ---------------------------------------------------------------------------
// StatusArea (QSystemTrayIcon + ~/.config/autostart/*.desktop)

namespace StatusArea {

static QPointer<QSystemTrayIcon> trayIcon;
static QPointer<QMenu> trayMenu;
static Cell<bool> loginEnabled{false};
static QString currentAppIcon;
static std::string currentSource;
static std::vector<uint8_t> currentSourceBytes;
static bool currentTemplate = false;
static bool currentDark = false;
static bool usingDynamicSource = false;
static QElapsedTimer lastPanelDeactivateDismiss;

bool IsStatusPanel(Win const& win) {
    return app && app->statusItem && app->statusItem->panel && *app->statusItem->panel &&
        win.Def().id == app->statusItem->panel;
}

static void NotePanelDeactivateDismiss() {
    lastPanelDeactivateDismiss.restart();
}

static void HidePanelIfVisible(char const* panelId) {
    if (!panelId || !*panelId) return;
    for (auto const& w : WindowManager::all) {
        if (w && !w->closed && w->Def().id == panelId && w->window && w->window->isVisible()) {
            w->hiddenByDeactivate = false;
            w->window->hide();
            w->ScheduleReport();
            break;
        }
    }
}

static bool StatusBarIsDark() {
    QString desktop = qEnvironmentVariable("XDG_CURRENT_DESKTOP");
    for (QString const& part : desktop.split(QLatin1Char(':'), Qt::SkipEmptyParts)) {
        if (part.compare(QStringLiteral("GNOME"), Qt::CaseInsensitive) == 0) {
            return true;
        }
    }
#if QT_VERSION >= QT_VERSION_CHECK(6, 5, 0)
    if (auto* hints = QGuiApplication::styleHints()) {
        auto scheme = hints->colorScheme();
        if (scheme == Qt::ColorScheme::Dark) return true;
        if (scheme == Qt::ColorScheme::Light) return false;
    }
#endif
    if (qApp) {
        QPalette pal = QGuiApplication::palette();
        return pal.color(QPalette::Window).lightness() < 128;
    }
    return false;
}

static QImage TintMonochrome(QImage const& src, bool dark) {
    QImage img = src.convertToFormat(QImage::Format_ARGB32);
    int shade = dark ? 255 : 0;
    for (int y = 0; y < img.height(); ++y) {
        QRgb* line = reinterpret_cast<QRgb*>(img.scanLine(y));
        for (int x = 0; x < img.width(); ++x) {
            int a = qAlpha(line[x]);
            line[x] = qRgba(shade, shade, shade, a);
        }
    }
    return img;
}

static QIcon LoadStaticStatusIcon(bool dark) {
    QString base = QCoreApplication::applicationDirPath();
    QIcon icon;
    static constexpr int kSides[] = {16, 22, 24, 32, 48, 64};
    for (int side : kSides) {
        QString rel = QStringLiteral("/icons/status/%1.png").arg(side);
        QString path = base + rel;
        if (!QFileInfo::exists(path)) {
            path = base + QStringLiteral("/resources") + rel;
        }
        if (!QFileInfo::exists(path)) continue;
        QImage img(path);
        if (img.isNull()) continue;
        icon.addPixmap(QPixmap::fromImage(TintMonochrome(img, dark)));
    }
    return icon;
}

static QImage LoadSourceImage(std::string const& raw, std::vector<uint8_t>* outServedBytes) {
    if (raw.empty()) return {};
    if (Host::Serves(raw)) {
        auto vec = Host::ServedBytes(raw);
        if (outServedBytes) *outServedBytes = vec;
        if (vec.empty()) return {};
        return QImage::fromData(vec.data(), static_cast<int>(vec.size()));
    }
    if (auto fp = Host::FilePath(raw)) {
        return QImage(*fp);
    }
    QString src = Wide(raw);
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
            QImage img(cand);
            if (!img.isNull()) return img;
        }
    }
    return {};
}

static QIcon BuildIconFromImage(QImage const& base, bool templated, bool dark) {
    QIcon icon;
    if (base.isNull()) return icon;
    static constexpr int kSides[] = {22, 32, 48};
    for (int side : kSides) {
        QImage scaled = base.scaled(side, side, Qt::KeepAspectRatio, Qt::SmoothTransformation);
        if (templated) {
            scaled = TintMonochrome(scaled, dark);
        }
        icon.addPixmap(QPixmap::fromImage(scaled));
    }
    return icon;
}

static QIcon FallbackTrayIcon(StatusItemDef const& def, bool dark) {
    if (def.image) {
        QIcon staticIcon = LoadStaticStatusIcon(dark);
        if (!staticIcon.isNull()) return staticIcon;
    }
    return LoadAppIcon(currentAppIcon);
}

static void ApplyTrayIcon(StatusItemDef const& def, std::string const& raw, bool templated, bool dark, bool force) {
    if (!trayIcon) return;
    bool isServed = !raw.empty() && Host::Serves(raw);
    std::vector<uint8_t> servedBytes;
    QImage sourceImg;
    bool bytesChanged = false;
    if (isServed) {
        sourceImg = LoadSourceImage(raw, &servedBytes);
        bytesChanged = (servedBytes != currentSourceBytes);
    }
    bool sourceChanged = (raw != currentSource) || bytesChanged;
    bool modeChanged = (templated != currentTemplate) || (dark != currentDark);
    if (!force && !sourceChanged && !modeChanged) return;

    currentSource = raw;
    currentSourceBytes = isServed ? std::move(servedBytes) : std::vector<uint8_t>{};
    currentTemplate = templated;
    currentDark = dark;

    if (!raw.empty()) {
        if (!isServed) {
            sourceImg = LoadSourceImage(raw, nullptr);
        }
        if (!sourceImg.isNull()) {
            QIcon icon = BuildIconFromImage(sourceImg, templated, dark);
            if (!icon.isNull()) {
                usingDynamicSource = true;
                trayIcon->setIcon(icon);
                return;
            }
        }
    }
    usingDynamicSource = false;
    trayIcon->setIcon(FallbackTrayIcon(def, dark));
}

static void TogglePanel(char const* panelId) {
    if (!panelId || !*panelId) return;
    std::string targetId(panelId);

    auto findPanel = [&]() -> std::shared_ptr<Win> {
        for (auto const& w : WindowManager::all) {
            if (w && !w->closed && w->Def().id == targetId) return w;
        }
        return nullptr;
    };

    auto existing = findPanel();
    if (existing && existing->window && existing->window->isVisible()) {
        lastPanelDeactivateDismiss.invalidate();
        existing->hiddenByDeactivate = false;
        existing->window->hide();
        existing->ScheduleReport();
        return;
    }
    if (lastPanelDeactivateDismiss.isValid() && lastPanelDeactivateDismiss.elapsed() < 350) {
        lastPanelDeactivateDismiss.invalidate();
        return;
    }
    lastPanelDeactivateDismiss.invalidate();

    if (!existing) {
        try {
            WindowManager::Open(targetId, "");
        } catch (Fault const& f) {
            bern::Report("cannot open status panel `" + targetId + "`: " + f.message);
            return;
        }
    }

    auto win = findPanel();
    if (!win || !win->window) return;
    win->hiddenByDeactivate = false;

    QRect trayGeo = trayIcon ? trayIcon->geometry() : QRect();
    bool hasTrayGeo = trayGeo.isValid() && !trayGeo.isEmpty();
    QPoint anchorRef = hasTrayGeo ? trayGeo.center() : QCursor::pos();
    QScreen* screen = QGuiApplication::screenAt(anchorRef);
    if (!screen) screen = QGuiApplication::primaryScreen();
    QRect avail = screen ? screen->availableGeometry() : QRect(0, 0, 1920, 1080);

    int winW = win->window->width();
    int winH = win->window->height();
    if (winW <= 0) winW = static_cast<int>(std::lround(win->Def().width.value_or(320.0)));
    if (winH <= 0) winH = static_cast<int>(std::lround(win->Def().height.value_or(400.0)));

    constexpr int kMargin = 8;
    constexpr int kGap = 6;
    int minX = avail.left() + kMargin;
    int maxX = std::max(minX, avail.right() - winW - kMargin + 1);
    int rawX = anchorRef.x() - winW / 2;
    int x = std::clamp(rawX, minX, maxX);

    int minY = avail.top() + kMargin;
    int maxY = std::max(minY, avail.bottom() - winH - kMargin + 1);
    int rawY = 0;
    if (hasTrayGeo) {
        if (trayGeo.center().y() < avail.center().y()) {
            rawY = trayGeo.bottom() + kGap;
        } else {
            rawY = trayGeo.top() - winH - kGap;
        }
    } else {
        rawY = (anchorRef.y() < avail.center().y()) ? minY : maxY;
    }
    int y = std::clamp(rawY, minY, maxY);

    win->window->setPosition(x, y);
    WindowManager::Show(*win);
}

void Menu::Item(Ctx const& c, QString const& label, bool enabled, bool checked, Act action) {
    if (!native) return;
    QAction* act = native->addAction(label);
    act->setEnabled(enabled);
    if (checked) {
        act->setCheckable(true);
        act->setChecked(true);
    }
    QObject::connect(act, &QAction::triggered, native, [c, action] {
        if (action) action(c);
    });
}

void Menu::Sub(QString const& label, std::function<void(Menu&)> build) {
    if (!native) return;
    QMenu* sub = native->addMenu(label);
    Menu child{sub};
    if (build) build(child);
}

void Menu::Divider() {
    if (native) native->addSeparator();
}

static bool ReadAutostartEnabled() {
    return QFileInfo::exists(AutostartDesktopPath());
}

static void WriteAutostartEnabled(bool enable) {
    QString path = AutostartDesktopPath();
    if (!enable) {
        QFile::remove(path);
        loginEnabled.Set(false);
        return;
    }
    QString exe = QCoreApplication::applicationFilePath();
    QString name = app ? Text::Tr(app->catalog.name) : QStringLiteral("Application");
    QString content = QStringLiteral(
        "[Desktop Entry]\n"
        "Type=Application\n"
        "Name=%1\n"
        "Exec=\"%2\" --at-login\n"
        "X-GNOME-Autostart-enabled=true\n")
                          .arg(name, exe);
    QFile f(path);
    if (f.open(QIODevice::WriteOnly | QIODevice::Truncate)) {
        f.write(content.toUtf8());
        loginEnabled.Set(true);
    }
}

Get LoginCurrent() {
    loginEnabled.Set(ReadAutostartEnabled());
    return [](Ctx const&) { return Value::Bool(loginEnabled.Get()); };
}

std::function<void(Ctx const&, Value const&)> LoginChange() {
    return [](Ctx const&, Value const& v) { WriteAutostartEnabled(R::Truthy(v)); };
}

void SetAppIcon(QString const& file) {
    currentAppIcon = file;
    if (!trayIcon || !app || !app->statusItem) return;
    if (!usingDynamicSource && !app->statusItem->image) {
        trayIcon->setIcon(LoadAppIcon(file));
    }
}

void Install() {
    if (!app || !app->statusItem || !QSystemTrayIcon::isSystemTrayAvailable()) return;
    loginEnabled.Set(ReadAutostartEnabled());

    auto const& def = *app->statusItem;
    currentSource.clear();
    currentSourceBytes.clear();
    currentTemplate = false;
    currentDark = StatusBarIsDark();
    usingDynamicSource = false;

    trayIcon = new QSystemTrayIcon(FallbackTrayIcon(def, currentDark), qApp);
    trayMenu = new QMenu();
    trayIcon->setContextMenu(trayMenu);

    QObject::connect(trayMenu, &QMenu::aboutToShow, trayMenu, [def] {
        if (!trayMenu) return;
        if (def.panel && *def.panel) {
            HidePanelIfVisible(def.panel);
        }
        trayMenu->clear();
        Ctx ctx;
        if (!WindowManager::all.empty()) ctx.win = WindowManager::all.front().get();
        Menu m{trayMenu.data()};
        if (def.menu) def.menu(ctx, m);
        if (def.loginItem) {
            trayMenu->addSeparator();
            QAction* autostart = trayMenu->addAction(Text::Tr("bern.app.open_at_login"));
            autostart->setCheckable(true);
            autostart->setChecked(ReadAutostartEnabled());
            QObject::connect(autostart, &QAction::triggered, trayMenu, [](bool checked) {
                WriteAutostartEnabled(checked);
            });
        }
        trayMenu->addSeparator();
        QAction* quitAct = trayMenu->addAction(Text::Tr("bern.menu.quit"));
        QObject::connect(quitAct, &QAction::triggered, qApp, [] { WindowManager::RequestQuit(); });
    });

    QObject::connect(trayIcon, &QSystemTrayIcon::activated, trayIcon, [def](QSystemTrayIcon::ActivationReason reason) {
        if (def.panel && *def.panel) {
            if (reason == QSystemTrayIcon::Trigger) {
                TogglePanel(def.panel);
            }
        } else if (reason == QSystemTrayIcon::Trigger || reason == QSystemTrayIcon::DoubleClick) {
            if (Host::onActivate) {
                Host::onActivate();
            }
        }
    });

    auto onThemeChanged = [def] {
        if (!trayIcon) return;
        bool dark = StatusBarIsDark();
        if (dark != currentDark) {
            ApplyTrayIcon(def, currentSource, currentTemplate, dark, true);
        }
    };
#if QT_VERSION >= QT_VERSION_CHECK(6, 5, 0)
    if (auto* hints = QGuiApplication::styleHints()) {
        QObject::connect(hints, &QStyleHints::colorSchemeChanged, trayIcon, [onThemeChanged](Qt::ColorScheme) {
            onThemeChanged();
        });
    }
#endif
    if (qApp) {
        QObject::connect(qApp, &QGuiApplication::paletteChanged, trayIcon, [onThemeChanged](QPalette const&) {
            onThemeChanged();
        });
    }

    Reactive::Run([def] {
        if (!trayIcon) return;
        Ctx ctx;
        if (!WindowManager::all.empty()) ctx.win = WindowManager::all.front().get();
        QString labelText = def.label ? def.label(ctx) : QString();
        QString titleText = def.title ? def.title(ctx) : QString();
        QString tip = titleText.isEmpty()
            ? labelText
            : (labelText.isEmpty() ? titleText : (labelText + QStringLiteral(" · ") + titleText));
        trayIcon->setToolTip(tip);

        if (def.source) {
            std::string raw = def.source(ctx);
            bool tpl = def.isTemplate ? def.isTemplate(ctx) : false;
            ApplyTrayIcon(def, raw, tpl, StatusBarIsDark(), false);
        }

        bool vis = def.shown ? def.shown(ctx) : true;
        trayIcon->setVisible(vis);
    });
}

void Uninstall() {
    if (trayIcon) {
        trayIcon->hide();
        trayIcon->deleteLater();
        trayIcon = nullptr;
    }
    if (trayMenu) {
        trayMenu->deleteLater();
        trayMenu = nullptr;
    }
    currentSource.clear();
    currentSourceBytes.clear();
    currentTemplate = false;
    usingDynamicSource = false;
    lastPanelDeactivateDismiss.invalidate();
}

}  // namespace StatusArea

// ---------------------------------------------------------------------------
// Development snapshots (`BERN_SNAPSHOT_DIR`)

namespace Snapshot {

static bool queued = false;

void CaptureAll() {
    auto dir = Dev::SnapshotDirectory();
    if (!dir) return;
    QDir().mkpath(*dir);
    for (auto const& w : WindowManager::all) {
        if (!w || !w->window || !w->window->isVisible()) continue;
        QString name = Wide(w->id);
        name.replace(QLatin1Char('#'), QLatin1Char('-'));
        QImage img = w->window->grabWindow();
        if (!img.isNull()) {
            Dev::SavePng(img, *dir + QLatin1Char('/') + name + QStringLiteral(".png"));
        }
    }
}

void Schedule() {
    if (!Dev::SnapshotDirectory() || queued) return;
    queued = true;
    Host::After(std::chrono::milliseconds(500), [] {
        queued = false;
        CaptureAll();
    });
}

}  // namespace Snapshot

// ---------------------------------------------------------------------------
// CLI IPC SessionCommand handler

namespace Session {

static void Send(uint64_t request, Bytes const& bytes) {
    if (Host::handle) bern_session_complete(Host::handle, request, bytes.data(), bytes.size());
    Snapshot::Schedule();
}

static void Complete(uint64_t request, uint32_t index, Value const& result) {
    Writer w;
    w.U8(0);
    w.U32(index);
    if (app && index < app->catalog.sessionResults.size()) {
        Codec::Encode(result, app->catalog.sessionResults[index], app->catalog.types, w);
    }
    Send(request, w.bytes);
}

static void Fail(uint64_t request, std::string const& code, std::string const& message) {
    Writer w;
    w.U8(1);
    w.Text(code);
    w.Text(message);
    Send(request, w.bytes);
}

static ControlEntry Find(std::string const& target) {
    ControlEntry const* found = nullptr;
    int matches = 0;
    for (auto const& [_, entry] : Controls::entries) {
        if (entry.target == target && entry.IsShown()) {
            found = &entry;
            ++matches;
        }
    }
    if (matches == 0) throw Fault{"target_not_found", "no mounted control `" + target + "`; see ui.inspect"};
    if (matches > 1) throw Fault{"target_ambiguous", "`" + target + "` is mounted in several places"};
    if (found->window && found->window->IsBlocked()) {
        throw Fault{"target_blocked", "`" + target + "` is blocked by close confirmation"};
    }
    if (found->enabled && !Reactive::Untrack([&] { return found->enabled(); })) {
        throw Fault{"target_unavailable", "`" + target + "` is disabled"};
    }
    return *found;
}

template <class F>
static F Need(ControlEntry const& entry, F const& action, char const* name) {
    if (!action) throw Fault{"target_unavailable", "`" + entry.target + "` (" + entry.role + ") does not support " + name};
    return action;
}

static Value Inspect() {
    auto opt = [](std::optional<std::string> const& s) {
        return s ? Value::Some(Value::Text(*s)) : Value::None();
    };
    Values rows;
    for (auto const& [_, entry] : Controls::entries) {
        if (!entry.IsShown()) continue;
        bool en = !entry.enabled || Reactive::Untrack([&] { return entry.enabled(); });
        auto label = entry.label ? Utf8(Reactive::Untrack([&] { return entry.label(); })) : std::string();
        auto val = entry.actions.value ? Reactive::Untrack([&] { return entry.actions.value(); }) : std::nullopt;
        std::optional<std::string> reason;
        if (entry.window && entry.window->IsBlocked()) reason = "blocked_by_modal";
        else if (!en) reason = "disabled";
        rows.push_back(Value::Record({
            Value::Text(entry.target),
            Value::Text(entry.window ? entry.window->id : std::string()),
            Value::Text(entry.role),
            Value::Text(label),
            Value::Bool(en),
            opt(val),
            opt(reason),
        }));
    }
    return Value::List(std::move(rows));
}

static void RunCommand(uint64_t request, uint32_t index, Reader& reader) {
    auto ok = [&](Value const& res) { Complete(request, index, res); };
    auto present = [request, index](std::shared_ptr<Win> const& win, auto fn) {
        fn(*win, [request, index](std::optional<Failure> const& fail) {
            if (!fail) Complete(request, index, Value::Unit());
            else Fail(request, fail->code, fail->message);
        });
    };

    switch (index) {
    case 0: ok(Inspect()); break;
    case 1: {
        auto e = Find(reader.Text());
        Need(e, e.actions.activate, "activate")();
        ok(Value::Unit());
        break;
    }
    case 2: {
        auto e = Find(reader.Text());
        auto txt = reader.Text();
        Need(e, e.actions.edit, "edit")(txt);
        ok(Value::Unit());
        break;
    }
    case 3: {
        auto e = Find(reader.Text());
        Need(e, e.actions.submit, "submit")();
        ok(Value::Unit());
        break;
    }
    case 4: {
        auto e = Find(reader.Text());
        bool on = reader.U8() != 0;
        Need(e, e.actions.setBool, "set_bool")(on);
        ok(Value::Unit());
        break;
    }
    case 5: {
        auto e = Find(reader.Text());
        double num = reader.F64();
        Need(e, e.actions.setNumber, "set_number")(num);
        ok(Value::Unit());
        break;
    }
    case 6: {
        auto e = Find(reader.Text());
        auto opt = reader.Text();
        if (!Need(e, e.actions.select, "select")(opt)) {
            throw Fault{"invalid_params", "`" + e.target + "` has no option `" + opt + "`"};
        }
        ok(Value::Unit());
        break;
    }
    case 7: {
        auto e = Find(reader.Text());
        if (!Need(e, e.actions.back, "back")()) throw Fault{"target_unavailable", "nothing to go back to"};
        ok(Value::Unit());
        break;
    }
    case 8: {
        auto kindId = reader.Text();
        std::string key;
        if (!reader.AtEnd() && reader.U8() != 0) key = reader.Text();
        ok(Value::Text(WindowManager::Open(kindId, key)));
        break;
    }
    case 9: {
        auto target = reader.Text();
        std::string key;
        bool hasKey = !reader.AtEnd() && reader.U8() != 0;
        if (hasKey) key = reader.Text();
        auto w = hasKey ? WindowManager::NamedOrKeyed(target, key) : WindowManager::Named(target);
        ok(WindowManager::RequestClose(w, true).ToValue());
        break;
    }
    case 10: {
        auto target = reader.Text();
        std::string key;
        bool hasKey = !reader.AtEnd() && reader.U8() != 0;
        if (hasKey) key = reader.Text();
        auto w = hasKey ? WindowManager::NamedOrKeyed(target, key) : WindowManager::Named(target);
        WindowManager::Show(*w);
        ok(Value::Unit());
        break;
    }
    case 11: {
        auto w = WindowManager::Named(reader.Text());
        auto conf = reader.Text();
        auto dec = reader.U32();
        if (dec > 2) throw Fault{"invalid_params", "unknown close decision"};
        WindowManager::ConfirmClose(w, conf, dec,
            [request, index](std::optional<CloseResult> const& res, std::optional<Failure> const& fail) {
                if (fail) Fail(request, fail->code, fail->message);
                else Complete(request, index, res->ToValue());
            });
        break;
    }
    case 12: throw Fault{"unknown_command", "window.list is answered by the runtime"};
    case 13: present(WindowManager::Named(reader.Text()), WindowManager::Minimize); break;
    case 14: present(WindowManager::Named(reader.Text()), WindowManager::Restore); break;
    case 15: present(WindowManager::Named(reader.Text()), WindowManager::Maximize); break;
    case 16: {
        auto w = WindowManager::Named(reader.Text());
        double x = reader.F64(), y = reader.F64();
        present(w, [x, y](Win& win, WindowManager::Complete done) { WindowManager::Move(win, x, y, std::move(done)); });
        break;
    }
    case 17: {
        auto w = WindowManager::Named(reader.Text());
        double width = reader.F64(), height = reader.F64();
        present(w, [width, height](Win& win, WindowManager::Complete done) { WindowManager::Resize(win, width, height, std::move(done)); });
        break;
    }
    case 18: ok(Value::Text(Text::PeekLanguage())); break;
    case 19: {
        auto lang = reader.Text();
        if (!Text::SetLanguage(lang)) throw Fault{"unsupported_language", "`" + lang + "` is not supported"};
        ok(Value::Unit());
        break;
    }
    case 20: {
        auto e = Find(reader.Text());
        Need(e, e.actions.focus, "focus")();
        ok(Value::Unit());
        break;
    }
    case 21: {
        auto e = Find(reader.Text());
        auto url = reader.Text();
        auto give = Need(e, e.actions.setFile, "set_file");
        if (!B::Accepts(url, e.actions.files)) {
            throw Fault{"unsupported_file", "`" + e.target + "` does not accept `" + url + "`"};
        }
        give(url);
        ok(Value::Unit());
        break;
    }
    case 25: {
        auto overlayId = reader.Text();
        if (!WindowManager::OverlayActive(overlayId)) {
            std::vector<std::shared_ptr<Win>> matched;
            for (auto const& w : WindowManager::all) {
                if (w->Def().overlay == overlayId) matched.push_back(w);
            }
            for (auto const& w : matched) WindowManager::RequestClose(w, true);
        }
        ok(Value::Unit());
        break;
    }
    case 26: {
        std::optional<std::string> targetId;
        if (!reader.AtEnd() && reader.U8() != 0) targetId = reader.Text();
        if (!reader.AtEnd() && reader.U8() != 0) (void)reader.Text();
        auto w = targetId ? WindowManager::Named(*targetId) : WindowManager::Default();
        WindowManager::ScreenshotAsync(*w,
            [request, index](Value const& res) { Complete(request, index, res); },
            [request](std::string const& code, std::string const& msg) { Fail(request, code, msg); });
        break;
    }
    default:
        throw Fault{"unknown_command", "unknown session command " + std::to_string(index)};
    }
}

void Handle(uint64_t request, Bytes const& bytes) {
    Reader r(bytes);
    uint32_t index = 0;
    try {
        index = r.U32();
    } catch (DecodeError const& e) {
        Fail(request, "invalid_request", e.what());
        return;
    }
    try {
        RunCommand(request, index, r);
    } catch (Fault const& f) {
        Fail(request, f.code, f.message);
    } catch (DecodeError const& e) {
        Fail(request, "invalid_request", e.what());
    }
}

}  // namespace Session

// ---------------------------------------------------------------------------
// 3-arg runtime entry point (called by generated `app_ui.cpp`'s 2-arg `Run`)

namespace {
class BernNoAutoMnemonicStyle final : public QProxyStyle {
public:
    using QProxyStyle::QProxyStyle;
    int styleHint(StyleHint hint, QStyleOption const* option = nullptr, QWidget const* widget = nullptr,
        QStyleHintReturn* returnData = nullptr) const override {
        if (hint == QStyle::SH_UnderlineShortcut) return 0;
        return QProxyStyle::styleHint(hint, option, widget, returnData);
    }
};
}  // namespace

int Run(int argc, char** argv, AppDef appDef) {
    QApplication qapp(argc, argv);
    // The KDE platform theme rewrites QQuickStyle during QApplication
    // construction; re-apply the selected style before the QML engine loads.
    ConfigureQuickControlsStyle();
    qapp.setStyle(new BernNoAutoMnemonicStyle(qapp.style()));
    qapp.setQuitOnLastWindowClosed(!appDef.statusItem.has_value());

    // Ensure freedesktop symbolic icons resolve reliably even under minimal
    // or offscreen platform plugins where no desktop icon theme is advertised.
    if (QIcon::themeName().isEmpty() || QIcon::themeName() == QStringLiteral("hicolor")) {
        if (QFileInfo::exists(QStringLiteral("/usr/share/icons/breeze"))) {
            QIcon::setThemeName(QStringLiteral("breeze"));
        } else if (QFileInfo::exists(QStringLiteral("/usr/share/icons/Adwaita"))) {
            QIcon::setThemeName(QStringLiteral("Adwaita"));
        }
    }
    if (QIcon::fallbackThemeName().isEmpty()) {
        QString cur = QIcon::themeName();
        if (cur.compare(QStringLiteral("Adwaita"), Qt::CaseInsensitive) != 0 &&
            QFileInfo::exists(QStringLiteral("/usr/share/icons/Adwaita"))) {
            QIcon::setFallbackThemeName(QStringLiteral("Adwaita"));
        } else if (QFileInfo::exists(QStringLiteral("/usr/share/icons/breeze"))) {
            QIcon::setFallbackThemeName(QStringLiteral("breeze"));
        }
    }

    app = &appDef;
    Text::Install(appDef.catalog);
#if __has_include("bern_pictures.h")
    bern::pictures::SetBundleId(appDef.catalog.bundleId);
#endif
    qapp.setApplicationName(Text::Tr(appDef.catalog.name));
    qapp.setApplicationVersion(Wide(appDef.catalog.version));
    qapp.setDesktopFileName(Wide(appDef.catalog.bundleId));
    qapp.setWindowIcon(LoadAppIcon());

    if (!Host::Claim(appDef.catalog.bundleId)) {
        return 0;
    }
    Host::EnsureSingleInstanceServer();

    // Ensure QQmlEngine + BernImageProvider (`image://bern/`) are initialized.
    (void)Engine();

    Host::onSessionRequest = [](uint64_t req, Bytes bytes) { Session::Handle(req, bytes); };
    Host::onChange = [] { Snapshot::Schedule(); };
    Host::onActivate = [] {
        if (!WindowManager::all.empty()) {
            WindowManager::Show(*WindowManager::all.front());
        } else if (app && !app->catalog.primary.empty()) {
            try { WindowManager::Open(app->catalog.primary, {}); } catch (Fault const&) {}
        }
    };
    Host::onOpen = [](std::vector<std::string> const& urls) {
        for (auto const& u : urls) {
            bern_files_opened(reinterpret_cast<uint8_t const*>(u.data()), u.size());
        }
    };

    // Hide/restore windows declaring `hide_on_deactivate`.
    QObject::connect(&qapp, &QGuiApplication::applicationStateChanged, &qapp, [](Qt::ApplicationState state) {
        bool active = (state == Qt::ApplicationActive);
        for (auto const& w : WindowManager::all) {
            if (!w || w->closed || !w->window || !w->hideOnDeactivateActive) continue;
            if (!active && w->window->isVisible()) {
                if (StatusArea::IsStatusPanel(*w)) {
                    w->hiddenByDeactivate = false;
                    w->window->hide();
                    w->ScheduleReport();
                    StatusArea::NotePanelDeactivateDismiss();
                } else {
                    w->hiddenByDeactivate = true;
                    w->window->hide();
                }
            } else if (active && w->hiddenByDeactivate) {
                w->hiddenByDeactivate = false;
                w->window->show();
            }
        }
        if (!active) {
            MemoryTrim::ScheduleIdleTrim(250);
        }
    });

    InstallOverlayHost();

    std::string resDir = Utf8(QCoreApplication::applicationDirPath() + QStringLiteral("/resources"));
    if (auto err = Host::Start(appDef.catalog, resDir)) {
        Report("engine start failed: " + *err);
        return 1;
    }

    Media::AttachExecutor();
    StatusArea::Install();
    MemoryTrim::ScheduleIdleTrim(3000);

    if (!Host::atLogin) {
        for (auto const& wdef : appDef.windows) {
            if (wdef.initialOpen) {
                try {
                    WindowManager::Open(wdef.id, {});
                } catch (Fault const& f) {
                    Report("open window " + wdef.id + " failed: " + f.message);
                }
            }
        }
    }

    if (!Host::openedFiles.empty() && Host::onOpen) {
        Host::onOpen(Host::openedFiles);
    }

    int code = qapp.exec();

    // Clean teardown order: windows -> parked pool -> deferred dispose -> tray -> media -> engine.
    auto remaining = WindowManager::all;
    for (auto const& w : remaining) {
        WindowManager::FinishClose(w, true);
    }
    WindowManager::DestroyParkedPool();
    DeferredDispose::FlushAll();
    StatusArea::Uninstall();
    UninstallOverlayHost();
    Media::DetachExecutor();
    Host::Stop();
    app = nullptr;
    return code;
}

}  // namespace bern::qt
