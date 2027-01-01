// Bern runtime for Linux / Qt 6: public runtime header for Qt Quick (QML)
// visual runtime, reactive UI context, layout containers, native Qt Quick
// Controls 2 & Qt Widgets bindings, drawing items, and window management.
// Generated build input; do not edit.

#pragma once

#include "bern_base.h"
#if __has_include("bern_pictures.h")
#include "bern_pictures.h"
#endif

#include <QAbstractNativeEventFilter>
#include <QAction>
#include <QApplication>
#include <QClipboard>
#include <QColor>
#include <QColorDialog>
#include <QCursor>
#include <QDate>
#include <QDateTime>
#include <QDesktopServices>
#include <QDir>
#include <QElapsedTimer>
#include <QEvent>
#include <QEventPoint>
#include <QFile>
#include <QFileDialog>
#include <QFileInfo>
#include <QFocusEvent>
#include <QFont>
#include <QFontDatabase>
#include <QFontMetricsF>
#include <QGuiApplication>
#include <QHoverEvent>
#include <QIcon>
#include <QImage>
#include <QInputDevice>
#include <QInputDialog>
#include <QInputMethod>
#include <QInputMethodEvent>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QKeyEvent>
#include <QKeySequence>
#include <QLinearGradient>
#include <QLocale>
#include <QMatrix4x4>
#include <QMenu>
#include <QMenuBar>
#include <QMessageBox>
#include <QMetaObject>
#include <QMimeData>
#include <QMouseEvent>
#include <QNetworkAccessManager>
#include <QNetworkReply>
#include <QObject>
#include <QPainter>
#include <QPainterPath>
#include <QPalette>
#include <QPen>
#include <QPixmapCache>
#include <QPointer>
#include <QPointingDevice>
#include <QPolygonF>
#include <QProxyStyle>
#include <QPushButton>
#include <QQmlComponent>
#include <QQmlContext>
#include <QQmlEngine>
#include <QQmlProperty>
#include <QQuickImageProvider>
#include <QQuickItem>
#include <QQuickPaintedItem>
#include <QQuickWindow>
#include <QRectF>
#include <QSGClipNode>
#include <QSGFlatColorMaterial>
#include <QSGGeometry>
#include <QSGGeometryNode>
#include <QSGNode>
#include <QSGRendererInterface>
#include <QSGSimpleRectNode>
#include <QSGSimpleTextureNode>
#include <QSGTexture>
#include <QSGTransformNode>
#include <QSGVertexColorMaterial>
#include <QScreen>
#include <QShortcut>
#include <QSizeF>
#include <QStandardPaths>
#include <QStyleHints>
#include <QSvgRenderer>
#include <QSystemTrayIcon>
#include <QTabletEvent>
#include <QTimer>
#include <QTouchEvent>
#include <QTransform>
#include <QUrl>
#include <QVariant>
#include <QVariantList>
#include <QVariantMap>
#include <QVector2D>
#include <QWheelEvent>
#include <QWindow>

#include <atomic>
#include <functional>
#include <list>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <string_view>
#include <unordered_map>
#include <utility>
#include <variant>
#include <vector>

namespace bern::qt {

using bern::BType;
using bern::Bytes;
using bern::Catalog;
using bern::Cell;
using bern::CommandDef;
using bern::DecodeError;
using bern::Done;
using bern::Effect;
using bern::Failure;
using bern::MediaOp;
using bern::PlayerState;
using bern::Reader;
using bern::Report;
using bern::Scope;
using bern::SessionDef;
using bern::TypeTable;
using bern::Utf8;
using bern::Value;
using bern::Values;
using bern::Version;
using bern::Wide;
using bern::Writer;

namespace Codec = bern::Codec;
namespace Reactive = bern::Reactive;
namespace Host = bern::Host;
namespace Media = bern::Media;
namespace Phase = bern::Phase;
namespace R = bern::R;
namespace Text = bern::Text;
namespace Dev = bern::Dev;
namespace Trace = bern::Trace;

struct Ctx;
struct Parent;
struct Page;
struct Win;
class BernBoxItem;
class BernSurfaceItem;
class BernCanvasItem;
class BernSvgItem;
class BernVideoItem;
class BernInteractionFilter;

using Get = std::function<Value(Ctx const&)>;
using Str = std::function<QString(Ctx const&)>;
using Act = std::function<void(Ctx const&)>;
using Build = std::function<void(Parent const&, Ctx const&)>;
using Branch = std::function<std::optional<int>(Ctx const&)>;
using TextFn = std::function<QString()>;

/// A writable session field bound to a control.
struct Field {
    int session = 0;
    int field = 0;
    bool operator==(Field const&) const = default;
};

/// What a window's close check found.
struct CloseCheck {
    bool needsConfirmation = false;
    QString message;
    /// Runs the declared save command; closing waits for its result.
    std::function<void(Ctx const&, Done)> save;
};

/// Write a QML property (including grouped properties like "border.color" or "icon.source").
inline bool SetQmlProp(QObject* obj, char const* name, QVariant const& val) {
    if (!obj || !name) return false;
    return QQmlProperty::write(obj, QString::fromLatin1(name), val);
}

namespace B {
struct MenuItemDef;
struct Motion;
struct Paint;
struct Transition;
struct Band;
struct PatternDef;
struct Look;
struct StyleDef;
struct Len;
struct SidebarRegistry;
struct TabsRegistry;
struct StaggerClock;
struct ScrollInfo;
struct SceneRoom;
class QmlNativeHost;
}  // namespace B

struct Win;

/// System tray icon and notification area menu.
namespace StatusArea {
struct Menu {
    QMenu* native = nullptr;
    void Item(Ctx const& c, QString const& label, bool enabled, bool checked, Act action);
    void Sub(QString const& label, std::function<void(Menu&)> build);
    void Divider();
};

Get LoginCurrent();
std::function<void(Ctx const&, Value const&)> LoginChange();
void SetAppIcon(QString const& file);
bool IsStatusPanel(Win const& win);
void Install();
void Uninstall();
}  // namespace StatusArea

/// Native window menu bar builder.
namespace MenuBarArea {
struct Menu {
    QMenu* native = nullptr;
    Win* win = nullptr;
    void Item(Ctx const& c, B::MenuItemDef const& def);
    void Sub(QString const& label, std::function<void(Menu&)> build);
    void Divider();
};

struct Builder {
    QMenuBar* bar = nullptr;
    Win* win = nullptr;
    void Menu(char const* role, QString const& label, std::function<void(MenuBarArea::Menu&)> build);
};

void Mount(Win& win, bool unifiedChrome = false);
}  // namespace MenuBarArea

/// A declared window kind.
struct WindowDef {
    std::string id;
    /// Text key of the title.
    std::string title;
    bool settings = false;
    std::optional<double> width, height, minWidth, minHeight;
    std::optional<double> maxWidth, maxHeight;
    /// `resizable`: 0 = both, 1 = horizontal, 2 = vertical, 3 = none.
    int resizable = 0;
    bool initialOpen = false;
    /// Global indices of the session types each instance owns.
    std::vector<int> sessions;
    Build render;
    std::function<CloseCheck(Ctx const&)> close;
    /// `role: dialog`: shown modally over the primary window.
    bool dialog = false;
    /// `role: utility`: compact floating always-on-top tool window.
    bool utility = false;
    /// `overlay: "..."`: anchors beside the named `bern::overlay`.
    std::string overlay;
    /// `chrome: unified`: page header integrates with the top bar.
    bool unified = false;
    /// `chrome: borderless`: frameless window with background/drag-area move.
    bool borderless = false;
    /// Explicit `WindowDragArea` declared inside this window.
    bool hasDragArea = false;
    /// `always_on_top`: keeps the window floating above regular windows.
    Get alwaysOnTop;
    /// `hide_on_deactivate`: hide this window while the application is inactive.
    std::function<bool(Ctx const&)> hideOnDeactivate;
    /// `snap_to_edges`: magnetically snap floating windows to screen edges on X11.
    std::function<bool(Ctx const&)> snapToEdges;
    /// `multi: true`: allow multiple simultaneous instances keyed by `window.key`.
    bool multi = false;
    /// `skip_taskbar`: hide from taskbar and window switchers.
    bool skipTaskbar = false;
    /// `backdrop`: `"default"`/`""`, `"solid"`, `"acrylic"`, `"material"`.
    Get backdrop;
    /// Per-window `appearance`: `"system"`/`""`, `"light"`, `"dark"`.
    Get windowAppearance;
    /// Reactive height in logical pixels (`height: <expr>`).
    Get dynamicHeight;
    /// Persist and restore window position and width across opens.
    bool persistFrame = false;
    /// Whether this auxiliary window may be parked and hot-reused across closes
    /// (statically excludes primary, dialog, multi, overlay, status-item panels,
    /// attach hosts/children, and windows with Query/Video/WebPage/NativeView).
    bool reusable = false;
    /// Seconds to wait after pointer leaves before `window.hovered` turns false.
    std::optional<double> hoverLeaveDelay;
    /// Host window id for an attached floating strip.
    std::string attachTo;
    /// `attach_edge`: 0 = none, 1 = top, 2 = bottom.
    int attachEdge = 0;
    /// Gap in logical pixels between host window and attached strip.
    double attachGap = 0.0;
    /// Horizontal inset in logical pixels on both sides relative to host window.
    double attachInset = 0.0;
    /// Click-through attached window (`Qt::WindowTransparentForInput`).
    bool passThrough = false;
    /// Show without stealing foreground focus (`Qt::WindowDoesNotAcceptFocus`).
    bool noActivate = false;
    /// Reactive visibility of an attached window while its host is open.
    Get shown;
    std::optional<double> idleAfter;
    std::function<bool(Ctx const&)> immersive;
    /// `idle_enabled`: idle detection switched on and off by state.
    std::function<bool(Ctx const&)> idleEnabled;
    /// `keep_screen_on`: prevent system display idle sleep while active & visible.
    std::function<bool(Ctx const&)> keepScreenOn;
    /// `WindowSet(accent:)`: an index into the accents of `style!`.
    std::function<int(Ctx const&)> accent;
    std::function<std::string(Ctx const&)> palette;
    /// `WindowSet(dynamic_color:)`: runtime toggle for following system accent.
    std::function<bool(Ctx const&)> dynamicColor;
    /// `WindowSet(appearance:)`: "light", "dark" or "" for the system's.
    std::function<char const*(Ctx const&)> appearance;
    /// `WindowSet(icon:)`: alternate icon asset path, or "" for default.
    std::function<std::string(Ctx const&)> icon;
    /// `WindowSet(font_family:)`: default font family across windows.
    Str fontFamily;
};

struct StatusItemDef {
    Str label;
    void (*menu)(Ctx const&, StatusArea::Menu&) = nullptr;
    bool loginItem = false;
    bool image = false;
    bool (*shown)(Ctx const&) = nullptr;
    std::function<std::string(Ctx const&)> source;
    bool (*isTemplate)(Ctx const&) = nullptr;
    Str title;
    char const* panel = nullptr;
};

struct MenuBarDef {
    void (*build)(Ctx const&, MenuBarArea::Builder&) = nullptr;
};

struct AppDef {
    Catalog catalog;
    std::vector<WindowDef> windows;
    /// The accents of `style!`, by index: light and dark sRGB.
    std::vector<std::pair<uint32_t, uint32_t>> accents;
    std::optional<StatusItemDef> statusItem;
    std::optional<MenuBarDef> menuBar;
};

extern AppDef const* app;

// ---------------------------------------------------------------------------
// Contexts & visibility links

struct LocalVar {
    std::string name;
    std::function<Value()> get;
    std::shared_ptr<LocalVar const> next;
};

struct RowKeys {
    std::function<std::string()> key;
    std::shared_ptr<RowKeys const> outer;
};

struct RailInfo {
    bool vertical = false;
    std::string anchor = "center";
    QPointer<BernBoxItem> panel;
};

struct ShownLink {
    Cell<bool> cell;
    std::shared_ptr<ShownLink const> outer;
};

inline bool IsShownTracked(std::shared_ptr<ShownLink const> const& link) {
    bool visible = true;
    for (auto cur = link.get(); cur; cur = cur->outer.get()) {
        if (!cur->cell.Get()) visible = false;
    }
    return visible;
}

inline bool IsShownPeeked(std::shared_ptr<ShownLink const> const& link) {
    for (auto cur = link.get(); cur; cur = cur->outer.get()) {
        if (!cur->cell.Peek()) return false;
    }
    return true;
}

/// A page with a header: titles, back actions, title widgets and tools.
struct Page : std::enable_shared_from_this<Page> {
    template <class T>
    struct Entry {
        int64_t id = 0;
        T value;
        std::shared_ptr<ShownLink const> shown;
    };

    std::vector<Entry<TextFn>> titles;
    std::vector<Entry<std::function<void()>>> backs;
    std::vector<Entry<QPointer<QQuickItem>>> titleWidgets;
    std::vector<std::pair<int64_t, std::shared_ptr<ShownLink const>>> hidden;
    int64_t next = 1;
    QPointer<BernBoxItem> tools;
    QPointer<BernBoxItem> leadingTools;
    Version version;
    Win* win = nullptr;
    bool inTitleBar = false;

    Page();

    void WatchShown(std::shared_ptr<ShownLink const> const& shown);

    template <class T>
    void Register(std::vector<Entry<T>> Page::*member, T item, std::shared_ptr<ShownLink const> shown = nullptr) {
        auto id = next++;
        (this->*member).push_back(Entry<T>{id, std::move(item), shown});
        version.Bump();
        WatchShown(shown);
        Reactive::OnCleanup([self = shared_from_this(), member, id] {
            std::erase_if(self.get()->*member, [id](auto const& entry) { return entry.id == id; });
            self->version.Bump();
        });
    }

    void PushTitle(TextFn title, std::shared_ptr<ShownLink const> shown = nullptr) {
        Register(&Page::titles, std::move(title), std::move(shown));
    }
    void PushBack(std::function<void()> back, std::shared_ptr<ShownLink const> shown = nullptr) {
        Register(&Page::backs, std::move(back), std::move(shown));
    }
    void PushTitleWidget(QQuickItem* widget, std::shared_ptr<ShownLink const> shown = nullptr) {
        Register(&Page::titleWidgets, QPointer<QQuickItem>(widget), std::move(shown));
    }
    void HideHeader(std::shared_ptr<ShownLink const> shown = nullptr);
    BernBoxItem* AddTools(bool leading = false);

    std::optional<QString> Title() const;
    std::function<void()> Back() const;
    QQuickItem* TitleWidget() const;
    bool HeaderHidden() const;
    bool HasLeadingTools() const;
    bool HasTools() const;
    bool HasHeaderContent() const;
    bool HeaderEmpty() const { return !HasHeaderContent() && !HasTools(); }
};

struct Ctx {
    Win* win = nullptr;
    std::string comp;
    std::shared_ptr<RowKeys const> keys;
    std::shared_ptr<LocalVar const> locals;
    std::shared_ptr<Page> page;
    bool toolbar = false;
    bool inTitleBar = false;
    bool inShell = false;
    bool inUnderBars = false;
    bool hasTooltip = false;
    std::optional<Field> nav;
    std::shared_ptr<ShownLink const> shown;
    std::string appearance;
    std::vector<std::array<double, 3>> shadows;
    std::shared_ptr<B::Paint const> foreground;
    std::shared_ptr<B::SidebarRegistry> sidebar;
    std::shared_ptr<B::TabsRegistry> tabs;
    std::shared_ptr<RailInfo const> rail;
    std::shared_ptr<B::StaggerClock> clock;
    std::shared_ptr<B::ScrollInfo> scroll;
    std::shared_ptr<B::SceneRoom> scene;

    Value Engine(int field) const { return Host::EngineValue(field); }
    Value Session(int session, int field) const;
    Value Local(std::string_view name) const {
        for (auto local = locals.get(); local; local = local->next.get()) {
            if (local->name == name) return local->get();
        }
        return Value::Unit();
    }

    Ctx Child(std::string component, std::initializer_list<std::pair<char const*, Get>> parameters = {}) const {
        auto parent = *this;
        std::shared_ptr<LocalVar const> next;
        for (auto const& [name, get] : parameters) {
            next = std::make_shared<LocalVar const>(LocalVar{name, [parent, get] { return get(parent); }, next});
        }
        auto child = *this;
        child.comp = std::move(component);
        child.locals = next;
        return child;
    }

    Ctx WithLocal(std::string name, std::function<Value()> get) const {
        auto child = *this;
        child.locals = std::make_shared<LocalVar const>(LocalVar{std::move(name), std::move(get), locals});
        return child;
    }
    Ctx WithKey(std::function<std::string()> rowKey) const {
        auto child = *this;
        child.keys = std::make_shared<RowKeys const>(RowKeys{std::move(rowKey), keys});
        return child;
    }
    Ctx WithPage(std::shared_ptr<Page> header) const {
        auto child = *this;
        child.page = std::move(header);
        return child;
    }
    Ctx Toolbar() const {
        auto child = *this;
        child.toolbar = true;
        return child;
    }
    Ctx TitleBar() const {
        auto child = *this;
        child.inTitleBar = true;
        return child;
    }
    Ctx WithShell() const {
        auto child = *this;
        child.inShell = true;
        return child;
    }
    Ctx WithTooltip() const {
        auto child = *this;
        child.hasTooltip = true;
        return child;
    }
    Ctx WithoutTooltip() const {
        auto child = *this;
        child.hasTooltip = false;
        return child;
    }
    Ctx WithNav(Field path) const {
        auto child = *this;
        child.nav = path;
        return child;
    }
    Ctx WithShown(Cell<bool> cell) const {
        auto child = *this;
        child.shown = std::make_shared<ShownLink const>(ShownLink{std::move(cell), shown});
        return child;
    }

    bool Shown() const { return IsShownTracked(shown); }
    bool PeekShown() const { return IsShownPeeked(shown); }

    std::string Target(std::string_view id) const {
        std::vector<std::string> rows;
        for (auto row = keys.get(); row; row = row->outer.get()) rows.push_back(row->key());
        auto target = comp + "." + std::string(id);
        for (auto row = rows.rbegin(); row != rows.rend(); ++row) target += "[" + *row + "]";
        return target;
    }

    Value WindowFlag(std::string_view name) const;
    Value Player(std::string_view player, std::string_view field) const;

    Value Read(Field field) const;
    Value Peek(Field field) const;
    bool Write(Field field, Value const& value) const;
};

// ---------------------------------------------------------------------------
// Parent & Region tree for ordered dynamic insertion / removal / reorder

struct Region {
    struct Entry {
        QPointer<QQuickItem> item;
        std::shared_ptr<Region> region;
    };
    std::vector<Entry> items;
    Region* up = nullptr;

    void Elements(std::vector<QQuickItem*>& output) const;
    int Count() const;
    int Offset() const;
};

/// Layout alignment modes for containers.
enum class Align : uint8_t { Stretch = 0, Leading = 1, Center = 2, Trailing = 3 };

struct Parent {
    QPointer<QQuickItem> container;
    std::shared_ptr<Region> region;
    bool isList = false;
    std::optional<Align> crossH;
    std::optional<Align> crossV;
    std::function<void(int, QQuickItem*)> insertFn;
    std::function<void(QQuickItem*)> removeFn;
    std::function<int()> sizeFn;
    std::shared_ptr<Region> root;
    bool flow = false;
    bool window = false;
    bool fillRows = false;

    static Parent Of(QQuickItem* panel);
    static Parent Window(QQuickItem* panel);
    static Parent OfList(QQuickItem* panel);
    static Parent Aligned(QQuickItem* panel, std::optional<Align> h, std::optional<Align> v);

    Parent Wrap(QQuickItem* panel) const;
    bool IsHorizontal() const;
    void Add(QQuickItem* item) const;
    Parent Sub() const;
    void Detach(QQuickItem* item) const;
    void Clear(bool immediate = false) const;
    void Reorder(std::vector<Parent> const& order) const;
    void Remove(Parent const& child) const;
};

// ---------------------------------------------------------------------------
// Controls registry for CLI & automation (`ui.inspect`, `ui.activate`, etc.)

struct Actions {
    std::function<void()> activate;
    std::function<void(std::string const&)> edit;
    std::function<void()> submit;
    std::function<void(bool)> setBool;
    std::function<void(double)> setNumber;
    std::function<bool(std::string const&)> select;
    std::function<bool()> back;
    std::function<std::optional<std::string>()> value;
    std::function<void()> focus;
    std::function<void(std::string const&)> setFile;
    char const* files = nullptr;
};

struct ControlEntry {
    std::string target;
    Win* window = nullptr;
    std::string role;
    TextFn label;
    std::function<bool()> enabled;
    Actions actions;
    std::shared_ptr<ShownLink const> shown;

    bool IsShown() const { return IsShownPeeked(shown); }
};

namespace Controls {
extern std::map<int64_t, ControlEntry> entries;
extern int64_t next;

void Register(Ctx const& ctx, std::string_view id, std::string role, TextFn label,
    std::function<bool()> enabled, Actions actions);
}  // namespace Controls

// ---------------------------------------------------------------------------
// Window facts, close state, and Win instance

struct PendingClose {
    std::string id;
    QString message;
    bool canSave = false;
    uint64_t draftRevision = 0;
    bool operator==(PendingClose const&) const = default;
};

struct Facts {
    uint8_t visibility = 0, size = 0;
    double x = 0, y = 0, width = 0, height = 0;
    bool focused = false;
    uint32_t actions = 0;
};

struct BoundedScrollOffsets {
    static constexpr size_t kMaxEntries = 256;
    std::list<std::pair<std::string, double>> lru;
    std::unordered_map<std::string, std::list<std::pair<std::string, double>>::iterator> index;

    std::optional<double> Find(std::string const& key);
    void Save(std::string const& key, double offset);
};

struct Win {
    int kind = 0;
    uint64_t generation = 0;
    std::string id;
    std::string key;
    std::unordered_map<int, std::vector<Cell<Value>>> cells;
    BoundedScrollOffsets scrollOffsets;

    QPointer<QQuickWindow> window;
    QPointer<BernBoxItem> root;
    QPointer<BernBoxItem> host;
    QPointer<QQuickItem> header;
    QPointer<BernBoxItem> holder;
    QPointer<QQuickItem> overlay;
    QPointer<QQuickItem> modalLayer;
    QPointer<QQuickItem> toastLayer;
    QPointer<QQuickItem> failureBar;
    QPointer<QMenuBar> menuBar;
    QPointer<QQuickItem> menuBarProxy;

    Cell<std::optional<PendingClose>> pending;
    bool allowClose = false;
    std::unique_ptr<Scope> scope = std::make_unique<Scope>();
    bool closed = false;
    bool parked = false;
    bool focused = false;
    Cell<bool> windowShown{true};
    QPointer<QTimer> surfaceTrimTimer;
    int failuresShown = 0;
    bool reportQueued = false;
    std::optional<std::array<double, 4>> lastFrame;
    std::shared_ptr<bool> life = std::make_shared<bool>(true);
    std::vector<std::pair<std::function<bool(Facts const&)>, std::function<void(std::optional<Failure> const&)>>> waits;

    Cell<bool> fullscreen{false};
    Cell<bool> maximized{false};
    Cell<bool> touch{false};
    Cell<bool> idle{false};
    Cell<bool> hovered{false};
    Cell<std::string> size{std::string("expanded")};
    double width = 1024.0;
    Cell<bool> isShort{false};
    Cell<bool> immersive{false};
    Cell<int> underBars{0};
    Cell<int> covering{0};
    Cell<int> barLook{0};
    Cell<double> captionHeight{36.0};

    std::string appearanceMode;
    std::string paletteJson;
    bool dynamicColorBound = false;
    bool dynamicColorActive = false;
    int accentIndex = -1;
    std::string backdropMode;
    QString iconFile;
    bool alwaysOnTopActive = false;
    bool hideOnDeactivateActive = false;
    bool snapToEdgesActive = false;
    bool restoringFrame = false;
    bool snapHasLastTarget = false;
    QPoint snapLastTarget;
    qint64 snapSuppressUntilMs = 0;
    int snapDeferCount = 0;
    bool hiddenByDeactivate = false;
    bool keepScreenOnRequested = false;
    bool screenInhibited = false;
    uint32_t screenSaverCookie = 0;
    QString portalInhibitHandle;
    qint64 inhibitRetryAfterMs = 0;
    bool wasMaximizedBeforeFullscreen = false;
    bool recordingShortcut = false;
    double targetHeight = 0.0;

    Win* owner = nullptr;
    Win* attachedHost = nullptr;
    std::vector<std::shared_ptr<Win>> attachedChildren;
    bool attachedShown = false;

    QPointer<QTimer> idleTimer;
    QPointer<QTimer> hoverLeaveTimer;
    QPointer<QTimer> snapSettleTimer;
    std::vector<std::pair<QPointer<QQuickItem>, double>> idleAreas;
    std::function<void()> idleRest;

    struct ShortcutReg {
        int64_t id = 0;
        QKeySequence seq;
        std::function<bool()> enabled;
        std::function<void()> trigger;
        bool quiet = false;
        std::optional<Field> hold;
        double holdAfter = 0.35;
        bool holding = false;
        QPointer<QTimer> holdTimer;
    };
    std::vector<std::shared_ptr<ShortcutReg>> shortcuts;
    int64_t nextShortcutId = 1;
    std::vector<std::shared_ptr<std::function<void()>>> onDeactivate;

    WindowDef const& Def() const { return app->windows[kind]; }
    ~Win();
    Cell<Value>& CellOf(Field field);
    bool Write(Field field, Value const& value);
    void Fail(Failure const& failure);
    bool IsBlocked() const { return pending.Peek().has_value(); }
    double Scale() const;
    Facts CurrentFacts();
    void Report();
    void ScheduleReport();
    void Perform(std::function<void()> change, std::function<bool(Facts const&)> satisfied,
        std::function<void(std::optional<Failure> const&)> complete);
};

std::function<void(Failure const&)> ShowIn(Ctx const& ctx);
void Dispatch(Ctx const& ctx, int command, Values const& args, Done done = nullptr);

namespace WindowOps {
void ToggleFullscreen(Ctx const& ctx, std::string const& kind, std::string const& key = {});
void Open(Ctx const& ctx, std::string const& kind, std::string const& key = {});
void Activate(Ctx const& ctx, std::string const& kind, std::string const& key = {});
void Close(Ctx const& ctx, std::string const& kind, std::string const& key = {});
}  // namespace WindowOps

namespace MediaOps {
inline void Send(Ctx const& ctx, MediaOp op, std::string const& player, Values const& args = {}) {
    Media::Send(op, player, args, ShowIn(ctx));
}
inline void Open(Ctx const& ctx, std::string const& player, Value const& source) {
    Send(ctx, MediaOp::Open, player, {source});
}
}  // namespace MediaOps

namespace Snapshot {
void Schedule();
void CaptureAll();
}  // namespace Snapshot

// ---------------------------------------------------------------------------
// Frame-sliced DeferredDispose queue & idle memory reclamation

namespace DeferredDispose {
inline constexpr double kBudgetMs = 1.2;
void Enqueue(std::unique_ptr<Scope> scope, std::vector<QPointer<QQuickItem>> items = {});
void EnqueueItem(QQuickItem* item);
void EnqueueScope(std::unique_ptr<Scope> scope);
void FlushAll();
bool Pending();
}  // namespace DeferredDispose

namespace MemoryTrim {
void ScheduleIdleTrim(int delayMs = 250);
void TrimNow(bool aggressive = false);
}  // namespace MemoryTrim

void TrimAverageImageColorCache(size_t maxEntries = 64);
void TrimIconImageCache(size_t maxEntries = 64);

// ---------------------------------------------------------------------------
// Qt QML engine, component factory, image provider & theme engine

QQmlEngine* Engine();
QQmlComponent* GetOrCompileQmlComponent(char const* qrcPath, char const* fallbackQml = nullptr);
QQmlComponent* GetOrCompileQmlSource(QString const& sourceOrUrl);
QObject* CreateQmlObject(char const* qrcPath, char const* fallbackQml = nullptr, QObject* parent = nullptr);
QQuickItem* CreateQmlItem(char const* qrcPath, char const* fallbackQml = nullptr, QQuickItem* parent = nullptr);
QQuickItem* WrapScope(QQuickItem* item, std::unique_ptr<Scope> scope);
void AttachScope(QObject* owner, std::unique_ptr<Scope> scope);
void UpdatePaletteCache(Win const* win);

/// Layout container modes for `BernBoxItem`.
enum class BoxMode : uint8_t {
    Column = 0,
    Row = 1,
    Layers = 2,
    Grid = 3,
    Flow = 4,
    Rail = 5,
    ScaleBox = 6,
    Free = 7,
};

/// Native QQuickItem layout container supporting Column/Row/Layers/Grid/Flow/Rail/ScaleBox.
/// Uses `QQuickItem::polish()` with re-entrancy guards and convergence epsilon to prevent
/// layout-time write-back jitter.
class BernBoxItem : public QQuickItem {
    Q_OBJECT
public:
    explicit BernBoxItem(BoxMode mode = BoxMode::Column, QQuickItem* parent = nullptr);
    ~BernBoxItem() override = default;

    BoxMode mode = BoxMode::Column;
    double gap = 0.0;
    double rowGap = -1.0;
    double padLeft = 0.0, padTop = 0.0, padRight = 0.0, padBottom = 0.0;
    Align crossH = Align::Stretch;
    Align crossV = Align::Stretch;
    bool baseline = false;
    bool fits = false;
    bool clipChildren = false;
    double minCellWidth = 160.0;
    double cellRatio = 0.0;
    double cellExtra = 0.0;
    float flowAlign = 0.0f;
    bool railVertical = false;
    std::string railAnchor = "center";
    double railOverhang = 0.0;
    double designWidth = 0.0;
    double designHeight = 0.0;
    std::optional<double> fixedWidth;
    std::optional<double> fixedHeight;
    std::optional<double> maxWidth;
    std::optional<double> minWidth;
    std::optional<double> minHeight;
    bool fillWidth = false;
    bool fillHeight = false;
    bool isWindowRoot = false;
    bool isSpacer = false;
    bool yieldsWidth = false;
    bool isolatesParentLayout = false;

    std::shared_ptr<Region> rootRegion;
    std::vector<QPointer<QQuickItem>> orderedChildren;
    std::function<void(QRectF const&)> onGeometry;
    std::function<void(QQuickItem*)> onChildAdded;

    void MarkDirty();
    void LayoutNow() {
        m_dirty = true;
        updatePolish();
    }
    void InvalidateFillCache();
    bool CachedFillsWidth() const;
    bool CachedFillsHeight() const;
    bool CachedYieldsWidth() const;
    void InsertOrdered(int index, QQuickItem* child);
    void RemoveOrdered(QQuickItem* child);

protected:
    void geometryChange(QRectF const& newGeometry, QRectF const& oldGeometry) override;
    void itemChange(ItemChange change, ItemChangeData const& value) override;
    void updatePolish() override;

private:
    bool m_layouting = false;
    bool m_dirty = false;
    bool m_geomDirty = false;
    uint64_t m_polishEpoch = 0;
    uint16_t m_polishCountInEpoch = 0;
    mutable bool m_fillCacheValid = false;
    mutable bool m_cachedFillsW = false;
    mutable bool m_cachedFillsH = false;
    mutable bool m_cachedYieldsW = false;
    void ComputeFillCache() const;
    void LayoutStack();
    void LayoutLayers();
    void LayoutGrid();
    void LayoutFlow();
    void LayoutRail();
    void LayoutScaleBox();
    void ConnectChildSignals(QQuickItem* child);
};

/// Lightweight pure-C++ Scene Graph surface item (replaces inline QML `Rectangle`
/// for high-frequency visual primitives like Divider, Skeleton, Layers backgrounds,
/// and Badge pills without QQmlComponent parsing or V4 JS allocation).
class BernSurfaceItem : public QQuickItem {
    Q_OBJECT
    Q_PROPERTY(QColor color READ color WRITE setColor)
    Q_PROPERTY(qreal radius READ radius WRITE setRadius)
    Q_PROPERTY(qreal cornerRadius READ radius WRITE setRadius)
    Q_PROPERTY(QColor borderColor READ borderColor WRITE setBorderColor)
    Q_PROPERTY(qreal borderWidth READ borderWidth WRITE setBorderWidth)
    Q_PROPERTY(bool bernBackground READ bernBackground WRITE setBernBackground)
public:
    explicit BernSurfaceItem(QQuickItem* parent = nullptr);
    ~BernSurfaceItem() override = default;

    QColor color() const { return m_color; }
    void setColor(QColor const& c);
    qreal radius() const { return m_radius; }
    void setRadius(qreal r);
    QColor borderColor() const { return m_borderColor; }
    void setBorderColor(QColor const& c);
    qreal borderWidth() const { return m_borderWidth; }
    void setBorderWidth(qreal w);
    bool bernBackground() const { return m_bernBackground; }
    void setBernBackground(bool v) { m_bernBackground = v; }

protected:
    QSGNode* updatePaintNode(QSGNode* oldNode, UpdatePaintNodeData* data) override;
    void geometryChange(QRectF const& newGeometry, QRectF const& oldGeometry) override;

private:
    QColor m_color = Qt::transparent;
    QColor m_borderColor = Qt::transparent;
    qreal m_radius = 0.0;
    qreal m_borderWidth = 0.0;
    bool m_bernBackground = false;
    bool m_dirty = true;
    QSizeF m_cachedSize;
    double m_cachedDpr = 1.0;
};

// ---------------------------------------------------------------------------
// Namespace B: all `style!` types, props structs, and 121+ UI builders

namespace B {

extern Cell<uint64_t> themeTick;
extern Cell<QString> globalFontFamily;
extern bool hasGlobalFontFamily;

/// A spring of `style!`: undamped period in seconds and damping ratio.
struct Motion {
    double period = 0.45;
    double damping = 1.0;
};

/// A color: a semantic role such as `accent`, or a pair of sRGB colors for
/// the light and dark appearance.
struct Paint {
    char const* role = nullptr;
    uint32_t light = 0, dark = 0;
    bool fixed = false;
    Paint() = default;
    Paint(char const* name) : role(name) {}
    Paint(std::nullptr_t, uint32_t lightColor, uint32_t darkColor)
        : light(lightColor), dark(darkColor), fixed(true) {}
    bool Given() const { return role || fixed; }
};

/// How an element appears or disappears.
struct Transition {
    enum Kind { Fade, Pop, Slide, Grow, Move };
    Kind kind = Fade;
    double from = 0.8;
    char const* edge = "bottom";
    double distance = 16;
    Motion const* motion = nullptr;
};

/// A band of a pattern.
struct Band {
    Paint color;
    double width = 0;
    double opacity = 1;
};

struct PatternDef {
    std::vector<Band> bands;
    bool twill = false;
};

/// The colors and transforms of one state of a styled control.
struct Look {
    std::optional<Paint> background, foreground, border, fill, indicator;
    std::optional<double> borderWidth, indicatorWidth;
    char const* indicatorEdge = nullptr;
    std::optional<std::array<double, 3>> shadow;
    std::optional<double> scaleX, scaleY, offsetX, offsetY, opacity;
    Motion const* motion = nullptr;
    bool system = false, quiet = false;
};

/// A control kind's (and variant's) style.
struct StyleDef {
    Look base;
    std::optional<Look> hover, pressed, selected, focus, disabled;
    std::optional<double> corner, padding;
    char const* size = nullptr;
    bool draws = false;
    Motion const* settle = nullptr;
};

/// A length: a number, or an expression it follows.
struct Len {
    std::optional<double> fixed;
    Get bound;
    Len() = default;
    explicit Len(double value) : fixed(value) {}
    explicit Len(Get getter) : bound(std::move(getter)) {}
    bool Given() const { return fixed.has_value() || static_cast<bool>(bound); }
    double Now(Ctx const& ctx) const {
        if (fixed) return *fixed;
        return bound ? R::AsDouble(bound(ctx)) : 0.0;
    }
};

struct ControlShape {
    bool capsule = false;
    Len height;
};

// --- Theme helpers ---
bool IsDark(QQuickItem* item);
bool IsDark(Win const* win);
bool IsDark(Ctx const& ctx);
QColor ColorOf(Win const* win, bool dark, Paint const& paint);
void SyncApplicationPalette(Win const* win, bool dark);
void ApplyStyle(QQuickItem* item, Win const* win, StyleDef const* style,
    bool hovered = false, bool pressed = false, bool selected = false,
    bool focused = false, bool disabled = false);
void ApplyStyle(QQuickItem* item, Ctx const& ctx, StyleDef const* style,
    bool hovered = false, bool pressed = false, bool selected = false,
    bool focused = false, bool disabled = false);
void ApplyShadow(QQuickItem* item, StyleDef const* style,
    bool hovered = false, bool pressed = false, bool selected = false,
    bool focused = false, bool disabled = false);
bool ReducedMotion();
int64_t PushReduceMotionHolder(bool active);
void SetReduceMotionHolder(int64_t token, bool active);
void PopReduceMotionHolder(int64_t token);
std::optional<std::string> ResourceUrl(char const* name);
bool Accepts(std::string const& url, char const* kind);
std::function<void()> FocusOf(QQuickItem* item);
QString IconUrl(std::string_view name, QColor const& color = QColor(), int sizePx = 20);
QImage RenderIconImage(std::string_view name, QColor const& color, int sizePx);
QString ResolveImageUrl(std::string const& raw, bool dark = false, bool templated = false,
    QColor const& tint = QColor(), double decodeMax = 0.0);

// --- Drawing ops ---
struct ShapeOp {
    char const* kind = "rect";
    std::optional<double> x, y, width, height, corner;
    std::optional<Paint> fill;
    std::optional<std::string> fillFrom;
    char const* fade = nullptr;
    std::optional<Paint> stroke;
    std::optional<double> strokeWidth;
    std::optional<double> dash, dashGap;
    std::optional<double> opacity;
};

struct SeriesOp {
    std::vector<double> values;
    std::optional<double> max;
    bool area = false;
    std::optional<Paint> fill, stroke;
    std::optional<double> strokeWidth, opacity;
};

struct PatternOp {
    PatternDef const* pattern = nullptr;
    std::optional<double> opacity;
};

using DrawOp = std::variant<ShapeOp, SeriesOp, PatternOp>;

struct CanvasProps {
    Len width, height;
    Str label;
    Motion const* animate = nullptr;
};

// --- Props structs (field order strictly aligned with C++20 designated initializers) ---

struct StackProps {
    char const* axis = "column";
    Len gap;
    Len padding;
    Len width;
    Len maxWidth;
    Len height;
    char const* align = nullptr;
    Motion const* animate = nullptr;
    Motion const* reflow = nullptr;
    Len paddingX;
    Len paddingY;
    bool titleBar = false;
};

struct GridProps {
    Len minWidth;
    Len gap;
    Len padding;
    Motion const* animate = nullptr;
    Motion const* reflow = nullptr;
    Len rowGap;
    Len paddingX;
    Len paddingY;
    std::optional<double> cellRatio;
    Len cellExtra;
    std::optional<double> stagger;
};

struct LayersProps {
    char const* align = nullptr;
    Len width;
    Len height;
    Motion const* animate = nullptr;
    Motion const* reflow = nullptr;
    StyleDef const* style = nullptr;
    Get enabled;
    bool underBars = false;
    bool covers = false;
};

struct ScaleBoxProps {
    Len width;
    Len height;
};

struct PositionedProps {
    Len x;
    Len y;
    Len width;
    Len height;
    Motion const* animate = nullptr;
    Get bleed;
};

struct MarqueeProps {
    Len duration;
    std::optional<double> phase;
    Get paused;
    Len opacity;
    char const* mode = nullptr;
    char const* align = nullptr;
    Get resetKey;
};

struct AccordionProps {
    Len count;
    Len selected;
    Len collapsedWidth;
    Len gap;
    Len height;
    Len corner;
    Motion const* animate = nullptr;
};

struct FlowProps {
    Len gap;
    float align = 0;
};

struct ControlGroupProps {
    Str label;
    Len height;
};

struct RailProps {
    char const* axis = nullptr;
    char const* anchor = nullptr;
    Len overhang;
};

struct PlaceProps {
    Len at, from, to;
    Motion const* animate = nullptr;
};

struct DecorateProps {
    Transition const* appear = nullptr;
    Transition const* disappear = nullptr;
    char const* hero = nullptr;
    Get heroKey;
    Motion const* heroMotion = nullptr;
    bool reveal = false;
    char const* appearance = nullptr;
    char const* tint = nullptr;
    Get nudge;
    Motion const* nudgeMotion = nullptr;
    Get nudgeKey;
    std::optional<double> nudgeScale;
    Get spin;
    std::optional<double> spinPeriod;
    std::optional<double> glow;
    std::optional<double> glowOpacity;
    std::optional<double> glowCorner;
    Len blur;
    std::optional<double> blurCorner;
    Motion const* blurMotion = nullptr;
    Len opacity;
    Motion const* opacityMotion = nullptr;
    std::optional<double> appearDelay;
    Get reduceMotion;
    std::optional<double> scrollScale;
    std::optional<double> scrollOpacity;
    std::optional<double> scrollOriginX;
    std::optional<double> scrollOriginY;
    std::optional<double> idleArea;
    Get cursorHidden;
};

struct ScrollProps {
    char const* axis = nullptr;
    char const* snap = nullptr;
    std::optional<Field> position;
    char const* arrival = nullptr;
    Motion const* nudgeMotion = nullptr;
    Motion const* reflow = nullptr;
    bool hideIndicators = false;
    bool mouseIndicators = false;
    std::optional<double> openAt;
    Len openCenter;
    std::optional<double> anchor;
    std::optional<Field> browsing;
    std::optional<Field> page;
    bool crossWheel = false;
    Get dragScroll;
    Get restoreKey;
    Get scrollTo;
    Get scrollKey;
    Get clip;
};

struct FormProps {
    std::optional<double> gap;
    std::optional<double> rowHeight;
    std::optional<double> paddingX;
    std::optional<double> paddingY;
};

struct SectionProps {
    bool plain = false;
    std::optional<double> paddingX;
    std::optional<double> paddingY;
};

struct EachProps {
    Get items;
    int key = 0;
    char const* variable = "item";
    std::optional<double> stagger;
    Motion const* reflow = nullptr;
    char const* align = nullptr;
};

struct QueryProps {
    char const* id = nullptr;
    int query = 0;
    std::vector<Get> params;
    Str loading;
    Str failed;
    Str empty;
    char const* icon = nullptr;
    char const* variable = "item";
    bool grouped = false;
    Build statusHeader;
    Build skeleton;
};

struct MatchArm {
    std::optional<uint32_t> variant;
    Build build;
    std::vector<std::pair<char const*, int>> bindings;
};

struct SearchProps {
    char const* id = "";
    std::optional<Field> field;
    Str prompt;
    Act submit;
    Str panelPrompt;
    std::optional<double> width;
    std::optional<double> height;
    std::optional<double> fontSize;
    bool suggest = false;
    bool iconOnly = false;
    Motion const* grow = nullptr;
    Motion const* follow = nullptr;
    Motion const* shrink = nullptr;
};

struct SearchItemProps {
    char const* id = "";
    Str label;
    char const* icon = nullptr;
    Str detail;
    Str hint;
    Get navigation;
    Act action;
    std::optional<Field> pick;
    char const* files = nullptr;
};

struct SidebarItemProps {
    Get value;
    std::variant<char const*, std::function<std::string(Ctx const&)>> name = "";
    Str label;
    char const* icon = nullptr;
    StyleDef const* style = nullptr;
    Get badge;
};

struct SplitViewProps {
    char const* id = nullptr;
    Field selection;
    Get fallback;
    std::optional<SearchProps> search;
    std::optional<double> width;
    Get titled;
    StyleDef const* sidebarStyle = nullptr;
    StyleDef const* detailStyle = nullptr;
    std::optional<Field> collapsed;
    bool persistWidth = false;
    char const* persistKey = nullptr;
};

struct TabSpec {
    Get value;
    std::variant<char const*, std::function<std::string(Ctx const&)>> name = "";
    Str label;
    char const* icon = nullptr;
    bool iconOnly = false;
    Build build;
};

struct TabsProps {
    char const* id = nullptr;
    Field selection;
    Get fallback;
};

struct TabAccessory {
    Get shown;
    Build build;
};

struct InspectorProps {
    std::optional<Field> presented;
    std::optional<double> width;
};

struct TextProps {
    Str content;
    Str ruby;
    char const* style = nullptr;
    char const* emphasis = nullptr;
    char const* color = nullptr;
    char const* mark = nullptr;
    std::optional<double> lines;
    Len fontSize;
    Len lineHeight;
    bool markdown = false;
    Get bold;
    Len lit;
    Str litPath;
    Len litClock;
    Len litSince;
    Motion const* animate = nullptr;
    bool selectable = false;
    Get effect;
    Str fontFamily;
    char const* align = nullptr;
    Get streaming;
};

struct LabelProps {
    Str title;
    char const* icon = nullptr;
    char const* style = nullptr;
    std::optional<double> fontSize;
    char const* color = nullptr;
    bool iconOnly = false;
};

struct ImageProps {
    char const* source = nullptr;
    char const* darkSource = nullptr;
    Get url;
    Str label;
    Len width;
    Len height;
    char const* fit = nullptr;
    Motion const* animate = nullptr;
    Len corner;
    bool templated = false;
    std::optional<double> aspect;
    bool flies = false;
    bool covers = false;
    std::optional<double> decodeMax;
    Len saturation;
    Build placeholder = nullptr;
    double blur = 0.0;
    double blurDownsample = 0.0;
};

struct SkeletonProps {
    Len width;
    Len height;
    std::optional<double> fraction;
    Len maxWidth;
    std::optional<double> aspect;
    Len corner;
    char const* shape = nullptr;
    double baseOpacity = 0.07;
    bool pulse = true;
};

struct ProgressProps {
    Get value;
    std::optional<double> total;
    Str label;
    bool ring = false;
    std::optional<double> width;
    std::optional<double> strokeWidth;
};

struct ToastProps {
    Str content;
    char const* icon = nullptr;
    Get key;
    std::optional<double> duration;
    Motion const* motion = nullptr;
};

struct MenuItemDef {
    char const* id = "";
    Str label;
    char const* icon = nullptr;
    char const* role = nullptr;
    Get enabled;
    Get checked;
    Act action;
    std::optional<Field> pick;
    std::optional<Field> save;
    Str suggestedName;
    char const* files = nullptr;
    std::optional<Field> paste;
    char const* shortcut = nullptr;
    Str boundShortcut;
    /// Optional per-item context for entries created inside dynamic `Menu` control flow.
    std::optional<Ctx> ctx;
};

struct MenuLook {
    bool iconOnly = false;
    std::optional<ControlShape> shape;
    bool hideDisabled = false;
    char const* placement = nullptr;
    bool bold = false;
};

struct PointerEventsProps {
    Act doubleTap;
    std::vector<std::optional<MenuItemDef>> menu;
    Act wheelUp;
    Act wheelDown;
    Act hover;
    double hoverDelay = 0;
    std::optional<Field> hoverState;
    bool own = false;
};

struct ButtonProps {
    char const* id = "";
    Str label;
    char const* icon = nullptr;
    char const* role = nullptr;
    char const* prominence = nullptr;
    char const* cursor = nullptr;
    Get enabled;
    Act action;
    StyleDef const* style = nullptr;
    std::optional<Field> pick;
    std::optional<Field> save;
    Str suggestedName;
    char const* files = nullptr;
    std::optional<Field> paste;
    std::optional<ControlShape> shape;
    bool fill = false;
    std::optional<double> iconSize;
    Get iconProgress;
    char const* badgeIcon = nullptr;
    Get badgeVisible;
    char const* color = nullptr;
    std::vector<std::optional<MenuItemDef>> menu;
    Act doubleTap;
    Get windowDrag;
    Get repeat;
    double repeatDelay = 0.35;
    double repeatInterval = 0.1;
};

struct IconButtonProps {
    char const* id = "";
    Str label;
    char const* icon = "circle";
    char const* role = nullptr;
    char const* prominence = nullptr;
    char const* cursor = nullptr;
    Get enabled;
    Act action;
    StyleDef const* style = nullptr;
    std::optional<Field> pick;
    std::optional<Field> save;
    Str suggestedName;
    char const* files = nullptr;
    std::optional<Field> paste;
    std::optional<ControlShape> shape;
    bool fill = false;
    std::optional<double> iconSize;
    Get iconProgress;
    char const* badgeIcon = nullptr;
    Get badgeVisible;
    char const* color = nullptr;
    std::vector<std::optional<MenuItemDef>> menu;
    Act doubleTap;
    Get repeat;
    double repeatDelay = 0.35;
    double repeatInterval = 0.1;
};

struct TextInputProps {
    char const* id = "";
    Str label;
    bool labelHidden = false;
    std::optional<Field> field;
    Get current;
    std::function<void(Ctx const&, Value const&)> change;
    Str prompt;
    char const* kind = nullptr;
    Act submit;
};

struct NumberInputProps {
    char const* id = "";
    Str label;
    std::optional<Field> field;
    Act then;
    Get current;
    std::function<void(Ctx const&, Value const&)> change;
    std::optional<double> min;
    std::optional<double> max;
    std::optional<double> step;
    int precision = 0;
    Get enabled;
    bool labelHidden = false;
};

struct SwitchProps {
    char const* id = "";
    Str label;
    std::optional<Field> field;
    Act then;
    Get current;
    std::function<void(Ctx const&, Value const&)> change;
    char const* style = nullptr;
    char const* icon = nullptr;
    bool labelHidden = false;
    std::optional<ControlShape> shape;
    StyleDef const* look = nullptr;
};

struct SliderProps {
    char const* id = "";
    Str label;
    std::optional<Field> field;
    Get current;
    std::function<void(Ctx const&, Value const&)> change;
    bool continuous = false;
    std::optional<double> min, max, step;
    char const* minIcon = nullptr;
    char const* maxIcon = nullptr;
    Act commit;
    bool labelHidden = false;
    std::optional<Field> hover;
    bool vertical = false;
};

struct ColorPickerProps {
    char const* id = "";
    Str label;
    std::optional<Field> field;
    Get current;
    std::function<void(Ctx const&, Value const&)> change;
    Act commit;
    bool labelHidden = false;
    double width = 0;
    double height = 0;
    double corner = -1;
};

struct DatePickerProps {
    char const* id = "";
    Str label;
    std::optional<Field> field;
    Act then;
    Get current;
    std::function<void(Ctx const&, Value const&)> change;
    Get min;
    Get max;
    Get enabled;
    bool labelHidden = false;
};

struct TimePickerProps {
    char const* id = "";
    Str label;
    std::optional<Field> field;
    Act then;
    Get current;
    std::function<void(Ctx const&, Value const&)> change;
    double min = 0.0;
    double max = 1439.0;
    double step = 1.0;
    Get enabled;
    bool labelHidden = false;
};

struct PickOption {
    uint32_t value = 0;
    char const* name = "";
    Str label;
};

struct PickerProps {
    char const* id = "";
    Str label;
    std::optional<Field> field;
    Act then;
    Get current;
    std::function<void(Ctx const&, Value const&)> change;
    std::vector<PickOption> options;
    Str prompt;
    char const* style = nullptr;
    bool labelHidden = false;
    std::optional<ControlShape> shape;
};

struct DynamicPickerProps {
    char const* id = "";
    Str label;
    std::optional<Field> field;
    Act then;
    Get current;
    std::function<void(Ctx const&, Value const&)> change;
    Get items;
    int keyField = 0;
    int labelField = 0;
    bool keyIsInt = false;
    char const* labelEnum = nullptr;
    Str prompt;
    char const* style = nullptr;
    bool labelHidden = false;
    std::optional<ControlShape> shape;
};

struct TooltipProps {
    Str content;
    char const* keys = nullptr;
    Str boundKeys;
    char const* placement = nullptr;
    Str detail;
    double detailDelay = 500.0;
};

struct BannerProps {
    char const* id = nullptr;
    char const* severity = nullptr;
    Str title;
    Str content;
    char const* icon = nullptr;
    Str dismissLabel;
    Act dismiss;
};

struct DisclosureProps {
    char const* id = "";
    Str label;
    char const* icon = nullptr;
    std::optional<Field> field;
    Act then;
    Get current;
    std::function<void(Ctx const&, Value const&)> change;
};

struct AlertActionDef {
    char const* id = "";
    Str label;
    char const* role = nullptr;
    Get enabled;
    Act action;
};

struct AlertProps {
    Str title;
    Str message;
    std::vector<AlertActionDef> actions;
    Act dismiss;
};

struct EmptyStateProps {
    Str title;
    Str message;
    char const* icon = nullptr;
};

struct BadgeProps {
    Str content;
    char const* tone = "neutral";
    char const* icon = nullptr;
};

struct AvatarProps {
    Str label;
    char const* source = nullptr;
    Get url;
    Len size;
    char const* shape = "circle";
};

struct TableColumnDef {
    Str title;
    std::optional<double> width;
    Get sorted;
    Get descending;
    Act sort;
    Build cell;
};

struct TableProps {
    char const* id = "";
    Str label;
    Get items;
    int key = 0;
    char const* variable = "item";
    std::optional<Field> selection;
    Act primary;
};

struct TreeViewProps {
    char const* id = "";
    Str label;
    Get items;
    int key = 0;
    int parent = 0;
    char const* variable = "";
    std::optional<Field> selection;
    std::optional<Field> expanded;
    Act action;
};

struct SplitPaneProps {
    char const* id = nullptr;
    bool vertical = false;
    std::optional<Field> ratio;
    Len minFirst;
    Len minSecond;
};

struct ReorderableProps {
    char const* id = "";
    Str label;
    Get items;
    int key = 0;
    char const* variable = "";
    Field from;
    Field to;
    Act action;
};

struct BottomSheetProps {
    char const* detents = "medium";
    bool dragIndicator = true;
    Act dismiss;
};

struct ModalProps {
    Len width;
    Len height;
    bool cover = false;
    Transition const* appear = nullptr;
    Transition const* disappear = nullptr;
    std::optional<double> appearDelay;
    Act dismiss;
};

struct RefreshableProps {
    char const* id = "";
    Get refreshing;
    Act action;
};

struct PopoverButtonProps {
    char const* id = "";
    Str label;
    char const* icon = nullptr;
    std::optional<Field> presented;
    bool windowTheme = false;
    StyleDef const* style = nullptr;
    Get current;
    std::function<void(Ctx const&, Value const&)> change;
    bool plain = false;
    std::optional<double> iconSize;
    std::optional<ControlShape> shape;
    char const* placement = nullptr;
};

struct SplitButtonProps {
    char const* id = "";
    Str label;
    char const* icon = nullptr;
    std::optional<Field> field;
    Act then;
    Get current;
    std::function<void(Ctx const&, Value const&)> change;
    Str more;
    std::optional<ControlShape> shape;
};

struct DropProps {
    char const* id = "";
    Str label;
    std::optional<Field> field;
    char const* files = nullptr;
    std::optional<Field> over;
    bool opens = false;
    Act action;
};

struct GestureProps {
    char const* id = "";
    Str label;
    std::optional<Field> field;
    double min = 0, max = 1;
    char const* axis = nullptr;
    std::optional<double> distance;
    bool track = false;
    Act action;
    bool continuous = false;
    std::optional<Field> active;
    Act onCommit;
};

struct ShortcutInputProps {
    char const* id = "";
    Str label;
    Get current;
    std::function<void(Ctx const&, Value const&)> change;
    Str prompt;
    Str empty;
    Get enabled;
    bool labelHidden = false;
};

struct KeyShortcutProps {
    char const* keys = nullptr;
    Str bound;
    Get enabled;
    bool quiet = false;
    Act action;
    std::optional<Field> hold;
    std::optional<double> holdAfter;
};

struct TimerProps {
    std::optional<double> interval;
    Get enabled;
    Act action;
};

struct WatchProps {
    Get value;
    Act action;
};

struct SvgProps {
    char const* source = nullptr;
    Str label;
    Len width;
    Len height;
    char const* fit = nullptr;
    Get playing;
    Get speed;
    Get restart;
    Str data;
    bool externalLinks = false;
    bool interactive = true;
};

struct VideoProps {
    char const* id = "";
    Get source;
    char const* player = nullptr;
    Str label;
    bool controls = true;
    char const* fit = nullptr;
    bool fillsContainer = false;
    Len corner;
    Motion const* animate = nullptr;
};

struct WebPageProps {
    Str url;
    Str cookiesFile;
    Str cookieDomain;
    Str userAgent;
    Str closeOn;
    Str initScript;
    Str label;
    Act action;
};

/// Descriptor structs emitted by `native.rs` for `.qt.qml` NativeViews.
struct QmlNativeValue {
    std::string name;
    std::function<Value()> get;
};
struct QmlNativeText {
    std::string name;
    std::function<QString()> get;
};
struct QmlNativeDraft {
    std::string name;
    std::function<Value()> get;
    std::function<void(Value const&)> set;
};
struct QmlNativeAction {
    std::string id;
    std::function<QString()> label;
    std::function<void()> run;
};
struct QmlNativeNumber {
    std::string id;
    std::function<QString()> label;
    std::function<double()> get;
    double min = 0.0;
    double max = 1.0;
    std::optional<double> step;
    std::function<void(double)> set;
};
struct QmlNativeBool {
    std::string id;
    std::function<QString()> label;
    std::function<bool()> get;
    std::function<void(bool)> set;
};
struct QmlNativeInput {
    std::string id;
    std::function<QString()> label;
    std::function<QString()> get;
    std::function<void(QString const&)> set;
};

struct QmlNativeHost {
    std::string id;
    QString url;
    std::function<QString()> label;
    std::function<bool()> isDark;
    std::function<QColor(char const*)> themeRole;
    std::vector<QmlNativeValue> values;
    std::vector<QmlNativeText> texts;
    std::vector<QmlNativeDraft> drafts;
    std::vector<QmlNativeAction> actions;
    std::vector<QmlNativeNumber> numbers;
    std::vector<QmlNativeBool> bools;
    std::vector<QmlNativeInput> inputs;
};

/// Bridge QObject exposed to `.qt.qml` NativeViews as `bern` context property.
class QmlNativeBridge : public QObject {
    Q_OBJECT
    Q_PROPERTY(QVariantMap props READ props NOTIFY propsChanged)
    Q_PROPERTY(bool isDark READ isDark NOTIFY themeChanged)
    Q_PROPERTY(QColor accent READ accent NOTIFY themeChanged)
    Q_PROPERTY(QColor surface READ surface NOTIFY themeChanged)
    Q_PROPERTY(QColor textPrimary READ textPrimary NOTIFY themeChanged)
    Q_PROPERTY(QColor textSecondary READ textSecondary NOTIFY themeChanged)
    Q_PROPERTY(QColor border READ border NOTIFY themeChanged)
public:
    explicit QmlNativeBridge(Win* win, QObject* parent = nullptr);

    QVariantMap props() const { return m_props; }
    bool isDark() const;
    QColor accent() const;
    QColor surface() const;
    QColor textPrimary() const;
    QColor textSecondary() const;
    QColor border() const;

    void BeginPropsBatch();
    void EndPropsBatch();
    void SetProp(QString const& key, QVariant const& val);
    void SetProps(QVariantMap const& updates);
    void RegisterAction(QString const& name, std::function<void(QVariant const&)> fn);
    void NotifyTheme();

    Q_INVOKABLE QColor role(QString const& roleName) const;
    Q_INVOKABLE void invoke(QString const& actionName, QVariant const& arg = QVariant());

signals:
    void propsChanged();
    void themeChanged();

private:
    Win* m_win = nullptr;
    QVariantMap m_props;
    std::unordered_map<std::string, std::function<void(QVariant const&)>> m_actions;
    int m_batchDepth = 0;
    bool m_propsDirty = false;
};

// --- Layout, container, navigation & control-flow builders ---
void Stack(Parent const& p, Ctx const& c, StackProps props, Build children);
void LazyRow(Parent const& p, Ctx const& c, StackProps props, EachProps each, Build item);
void Grid(Parent const& p, Ctx const& c, GridProps props, Build children);
void LazyGrid(Parent const& p, Ctx const& c, GridProps props, EachProps each, Build item);
void Layers(Parent const& p, Ctx const& c, LayersProps props, Build children);
void ScaleBox(Parent const& p, Ctx const& c, ScaleBoxProps props, Build children);
void Positioned(Parent const& p, Ctx const& c, PositionedProps props, Build children);
void Marquee(Parent const& p, Ctx const& c, MarqueeProps props, Build children);
void Accordion(Parent const& p, Ctx const& c, AccordionProps props, Build children);
void Flow(Parent const& p, Ctx const& c, FlowProps props, Build children);
void ControlGroup(Parent const& p, Ctx const& c, ControlGroupProps props, Build children);
void Rail(Parent const& p, Ctx const& c, RailProps props, Build children);
void ScrollView(Parent const& p, Ctx const& c, ScrollProps props, Build children);
void Form(Parent const& p, Ctx const& c, Str title, FormProps props, Build children);
void Section(Parent const& p, Ctx const& c, Str title, Str footer, SectionProps props, Build children);
void SidebarSection(Parent const& p, Ctx const& c, Str title, Build children);
void List(Parent const& p, Ctx const& c, Build children);
void PreviewList(Parent const& p, Ctx const& c, Get items, int key, char const* variable,
    double itemHeight, double gap, double moreHeight, Build item);
void Each(Parent const& p, Ctx const& c, EachProps props, Build item);
void Query(Parent const& p, Ctx const& c, QueryProps props, Build body);
Build OwnQuery(Ctx const& c, QueryProps props, Build body);
void SplitPane(Parent const& p, Ctx const& c, SplitPaneProps props, Build first, Build second);

void SplitView(Parent const& p, Ctx const& c, SplitViewProps props, Build searchResults,
    Build header, Build footer, Build sidebar, Build detail, Build detailFooter = nullptr);
void SidebarItem(Parent const& p, Ctx const& c, SidebarItemProps props);
void Navigation(Parent const& p, Ctx const& c, char const* id, Field path, Build root,
    char const* var, Build destination);
void NavLink(Parent const& p, Ctx const& c, char const* id, Get route, Str label, Build children);
void Adaptive(Parent const& p, Ctx const& c, char const* id, std::array<Build, 4> layouts);
void Tabs(Parent const& p, Ctx const& c, TabsProps props, Build tabs,
    std::optional<TabAccessory> accessory = std::nullopt);
void Tab(Parent const& p, Ctx const& c, TabSpec spec);
void Inspector(Parent const& p, Ctx const& c, InspectorProps props, Build content, Build inspector);

void Spacer(Parent const& p);
void Divider(Parent const& p, Ctx const& c);
void WindowDragArea(Parent const& p, Ctx const& c, Build children);
void WindowButtons(Parent const& p, Ctx const& c);
void FocusRegion(Parent const& p, Ctx const& c, Build children);
void Toolbar(Parent const& p, Ctx const& c, Build children);
void LeadingToolbar(Parent const& p, Ctx const& c, Build children);

void Place(Parent const& p, Ctx const& c, PlaceProps props, Build build);
void Decorate(Parent const& p, Ctx const& c, DecorateProps props, Build build);
void SkeletonHost(Parent const& p, Ctx const& c, Get active, Build skeleton, Build content);
void PresentWhen(Parent const& p, Ctx const& c, Get condition, Build build);
void When(Parent const& p, Ctx const& c, Branch branch, std::vector<Build> builds);
void IfLet(Parent const& p, Ctx const& c, char const* var, Get value, Build then, Build otherwise = nullptr);
MatchArm Arm(std::optional<uint32_t> variant, Build build, std::vector<std::pair<char const*, int>> bindings = {});
void Match(Parent const& p, Ctx const& c, Get value, std::vector<MatchArm> arms, bool keepAlive = false);
Ctx Staggered(Ctx const& outer, double step);
void MountNativeView(Parent const& p, Ctx const& c, QQuickItem* item, char const* id = nullptr,
    bool fillWidth = true, bool fillHeight = true);
void MountQmlNativeView(Parent const& p, Ctx const& c, QmlNativeHost host);

// --- Content & interactive controls ---
void Text(Parent const& p, Ctx const& c, TextProps props);
void Label(Parent const& p, Ctx const& c, LabelProps props);
void Image(Parent const& p, Ctx const& c, ImageProps props, Build placeholder = nullptr);
void Skeleton(Parent const& p, Ctx const& c, SkeletonProps props);
void Progress(Parent const& p, Ctx const& c, ProgressProps props);
void Toast(Parent const& p, Ctx const& c, ToastProps props);

void Button(Parent const& p, Ctx const& c, ButtonProps props);
void ContentButton(Parent const& p, Ctx const& c, ButtonProps props, Build children);
void IconButton(Parent const& p, Ctx const& c, IconButtonProps props);
void TextInput(Parent const& p, Ctx const& c, TextInputProps props);
void NumberInput(Parent const& p, Ctx const& c, NumberInputProps props);
void Search(Parent const& p, Ctx const& c, SearchProps props, Build results);
void SearchPalette(Parent const& p, Ctx const& c, SearchProps props, Build results);
void SearchItem(Parent const& p, Ctx const& c, SearchItemProps props, Build children);
void Switch(Parent const& p, Ctx const& c, SwitchProps props);
void Slider(Parent const& p, Ctx const& c, SliderProps props);
void ColorPicker(Parent const& p, Ctx const& c, ColorPickerProps props);
void DatePicker(Parent const& p, Ctx const& c, DatePickerProps props);
void TimePicker(Parent const& p, Ctx const& c, TimePickerProps props);
void Picker(Parent const& p, Ctx const& c, PickerProps props);
void DynamicPicker(Parent const& p, Ctx const& c, DynamicPickerProps props);
void LanguagePicker(Parent const& p, Ctx const& c, char const* id, Str label, bool labelHidden);

void Tooltip(Parent const& p, Ctx const& c, TooltipProps props, Build children);
/// Shared Qt tooltip popup helpers used by generated `Tooltip()` and native views.
QObject* CreateBernTooltip(QQuickItem* anchor);
void SetBernTooltipsEnabled(bool enabled);
bool BernTooltipsEnabled();
void ShowBernTooltip(QObject* tip, QQuickItem* anchor, QString const& label, QString const& detail,
    QString const& keys, char const* placement = nullptr, double delayMs = 500.0);
void HideBernTooltip(QObject* tip);
void Banner(Parent const& p, Ctx const& c, BannerProps props, Build actions);
void Disclosure(Parent const& p, Ctx const& c, DisclosureProps props, Build children);
void Alert(Parent const& p, Ctx const& c, AlertProps props);
void EmptyState(Parent const& p, Ctx const& c, EmptyStateProps props, Build actions);
void Badge(Parent const& p, Ctx const& c, BadgeProps props);
void Avatar(Parent const& p, Ctx const& c, AvatarProps props);
void Table(Parent const& p, Ctx const& c, TableProps props, std::vector<TableColumnDef> columns,
    std::vector<std::optional<MenuItemDef>> menu = {});
void TreeView(Parent const& p, Ctx const& c, TreeViewProps props, Build item);
void Reorderable(Parent const& p, Ctx const& c, ReorderableProps props, Build item);
void BottomSheet(Parent const& p, Ctx const& c, BottomSheetProps props, Build children);
void Modal(Parent const& p, Ctx const& c, ModalProps props, Build children);
void Refreshable(Parent const& p, Ctx const& c, RefreshableProps props, Build children);
void PopoverButton(Parent const& p, Ctx const& c, PopoverButtonProps props, Build content);
void SplitButton(Parent const& p, Ctx const& c, SplitButtonProps props, Build content);
void Menu(Parent const& p, Ctx const& c, char const* id, Str label, char const* icon,
    MenuLook look, std::vector<std::optional<MenuItemDef>> items);
void Menu(Parent const& p, Ctx const& c, char const* id, Str label, char const* icon,
    MenuLook look, std::function<std::vector<std::optional<MenuItemDef>>(Ctx const&)> buildItems);

// --- Events & system hooks ---
void Drop(Parent const& p, Ctx const& c, DropProps props, Build children);
void Pinch(Parent const& p, Ctx const& c, GestureProps props, Build children);
void Swipe(Parent const& p, Ctx const& c, GestureProps props, Build children);
void ShortcutInput(Parent const& p, Ctx const& c, ShortcutInputProps props);
void PointerEvents(Parent const& p, Ctx const& c, PointerEventsProps props, Build children);
void KeyShortcut(Parent const& p, Ctx const& c, KeyShortcutProps props);
void Timer(Parent const& p, Ctx const& c, TimerProps props);
void Watch(Parent const& p, Ctx const& c, WatchProps props);
void Shortcut(Ctx const& c, char const* keys, char const* id, char const* action);
void Shortcut(Ctx const& c, Str boundKeys, char const* id, char const* action);
void DefaultFocus(Ctx const& c, char const* id);
void AutoFocus(Ctx const& c, char const* id);
void ScreenBrightness(Ctx const& c, Field available);

// --- Drawing, SVG, Video & WebPage ---
void Canvas(Parent const& p, Ctx const& c, CanvasProps props, std::function<std::vector<DrawOp>(Ctx const&)> ops);
void Svg(Parent const& p, Ctx const& c, SvgProps props);
void Video(Parent const& p, Ctx const& c, VideoProps props);
void WebPage(Parent const& p, Ctx const& c, WebPageProps props);

// --- Internal helpers shared across runtime translation units ---
QQuickItem* Header(std::shared_ptr<Page> page, TextFn fallback, bool showTitle, Win* win,
    bool unifiedChrome = false);
void PopulateMenu(QMenu* menu, Ctx const& ctx, std::vector<std::optional<MenuItemDef>> const& items,
    bool hideDisabled = false);
QKeySequence ParseShortcut(QString const& raw);
void PickFileForField(Ctx const& ctx, std::optional<Field> pick, std::optional<Field> save,
    Str const& suggestedName, char const* files, Act const& after);
void IsolateSubtreeVisibility(std::vector<QQuickItem*> const& roots, bool visible, Win* win);
/// Subscribe to viewport scroll/resize changes of an enclosing `ScrollView`.
void WatchScrollViewport(std::shared_ptr<ScrollInfo> const& info, std::function<void()> onViewport);
QQuickItem* ScrollFlickableOf(std::shared_ptr<ScrollInfo> const& info);

}  // namespace B

// ---------------------------------------------------------------------------
// Scene Graph (QQuickItem::updatePaintNode) items for Canvas, SVG, and Video
// (declared here for AUTOMOC)

class BernCanvasItem : public QQuickItem {
    Q_OBJECT
public:
    explicit BernCanvasItem(Win* win, QQuickItem* parent = nullptr);
    void SetOps(std::vector<B::DrawOp> ops, bool dark);

protected:
    QSGNode* updatePaintNode(QSGNode* oldNode, UpdatePaintNodeData* data) override;
    void geometryChange(QRectF const& newGeometry, QRectF const& oldGeometry) override;
    void releaseResources() override;

private:
    Win* m_win = nullptr;
    bool m_dark = false;
    bool m_dirty = true;
    QSizeF m_cachedSize;
    double m_cachedDpr = 1.0;
    std::vector<B::DrawOp> m_ops;
};

class BernSvgItem : public QQuickItem {
    Q_OBJECT
public:
    explicit BernSvgItem(QQuickItem* parent = nullptr);
    ~BernSvgItem() override;

    void Load(std::string const& key, QByteArray const& data);
    void Configure(bool playing, double speed, double restart, uint8_t fit,
        bool interactive, bool dark, bool reducedMotion, QColor const& textColor);
    void SetPageShown(bool shown);

protected:
    QSGNode* updatePaintNode(QSGNode* oldNode, UpdatePaintNodeData* data) override;
    void geometryChange(QRectF const& newGeometry, QRectF const& oldGeometry) override;
    void itemChange(ItemChange change, ItemChangeData const& value) override;
    void hoverMoveEvent(QHoverEvent* event) override;
    void hoverLeaveEvent(QHoverEvent* event) override;
    void mousePressEvent(QMouseEvent* event) override;
    void mouseReleaseEvent(QMouseEvent* event) override;
    void mouseMoveEvent(QMouseEvent* event) override;

private:
    void Tick();
    void UpdateTimerState();
    BernSvgPlayer* m_player = nullptr;
    std::string m_key;
    QImage m_image;
    bool m_frameDirty = false;
    bool m_pageShown = true;
    QTimer* m_timer = nullptr;
    QMetaObject::Connection m_windowVisibleConn;
    bool m_playing = true;
    bool m_interactive = true;
    double m_speed = 1.0;
    double m_restart = 0.0;
    uint8_t m_fit = 0;
    bool m_dark = false;
    bool m_reducedMotion = false;
    QColor m_textColor = Qt::black;
};

class BernVideoItem : public QQuickItem {
    Q_OBJECT
public:
    explicit BernVideoItem(QQuickItem* parent = nullptr);
    ~BernVideoItem() override;

    void SetFit(std::string const& fit);
    void SetCorner(double radius);
    void SetFrame(QImage const& img);
    void SetPageShown(bool shown);
    void AttachPlayer(std::string const& playerId, std::string const& windowId);
    void SetDirectSource(QString const& url);
    void Detach();

protected:
    QSGNode* updatePaintNode(QSGNode* oldNode, UpdatePaintNodeData* data) override;
    void geometryChange(QRectF const& newGeometry, QRectF const& oldGeometry) override;
    void itemChange(ItemChange change, ItemChangeData const& value) override;

private:
    struct FrameSinkState;
    static void OnKernelFrame(void* userdata, uint32_t width, uint32_t height, uint8_t const* pixels, size_t len);
    void AttachKernelSurfaceIfReady();
    void DetachKernelSurface();
    void SyncSurfaceSize();
    std::string m_player;
    std::string m_windowId;
    std::string m_fit = "contain";
    double m_corner = 0.0;
    uint64_t m_screenToken = 0;
    std::string m_kernelToken;
    std::shared_ptr<FrameSinkState> m_frameSink;
    uint64_t m_frameSinkId = 0;
    Media::SurfaceSize m_lastSurfaceSize{0, 0, 0.0};
    QMetaObject::Connection m_windowScreenConn;
    QImage m_frame;
    uint64_t m_frameSerial = 0;
    uint64_t m_uploadedSerial = 0;
    bool m_frameDirty = false;
    bool m_pageShown = true;
    QObject* m_directPlayer = nullptr;
};

/// Event filter for pointer events (double tap, context menu, wheel, hover, drop, gestures).
class BernInteractionFilter : public QObject {
    Q_OBJECT
public:
    explicit BernInteractionFilter(QObject* parent = nullptr) : QObject(parent) {}
    std::function<bool(QObject*, QEvent*)> handler;
protected:
    bool eventFilter(QObject* watched, QEvent* event) override {
        return handler ? handler(watched, event) : false;
    }
};

/// Dynamic QML signal-to-lambda relay (Qt 6 does not allow mixing `SIGNAL(...)`
/// with C++ lambdas directly). Owned by `owner` so it disconnects and frees
/// automatically when `owner` is destroyed.
class BernSignalRelay : public QObject {
    Q_OBJECT
public:
    explicit BernSignalRelay(QObject* parent = nullptr) : QObject(parent) {}
    std::function<void()> fnVoid;
    std::function<void(bool)> fnBool;
    std::function<void(int)> fnInt;
    std::function<void(double)> fnDouble;
    std::function<void(QString const&)> fnString;
    std::function<void(double, bool)> fnDoubleBool;

public Q_SLOTS:
    void onVoid() { if (fnVoid) fnVoid(); }
    void onBool(bool v) { if (fnBool) fnBool(v); }
    void onInt(int v) { if (fnInt) fnInt(v); }
    void onDouble(double v) { if (fnDouble) fnDouble(v); }
    void onString(QString const& v) { if (fnString) fnString(v); }
    void onDoubleBool(double v, bool b) { if (fnDoubleBool) fnDoubleBool(v, b); }
};

template <class Fn>
inline QMetaObject::Connection ConnectQml(QObject* sender, char const* signal, QObject* owner, Fn&& fn) {
    if (!sender || !signal) return {};
    auto* relay = new BernSignalRelay(owner ? owner : sender);
    if constexpr (std::is_invocable_v<Fn>) {
        relay->fnVoid = std::forward<Fn>(fn);
        return QObject::connect(sender, signal, relay, SLOT(onVoid()));
    } else if constexpr (std::is_invocable_v<Fn, double, bool>) {
        relay->fnDoubleBool = std::forward<Fn>(fn);
        return QObject::connect(sender, signal, relay, SLOT(onDoubleBool(double,bool)));
    } else if constexpr (std::is_invocable_v<Fn, QString const&>) {
        relay->fnString = std::forward<Fn>(fn);
        return QObject::connect(sender, signal, relay, SLOT(onString(QString)));
    } else if constexpr (std::is_invocable_v<Fn, bool> && !std::is_invocable_v<Fn, double>) {
        relay->fnBool = std::forward<Fn>(fn);
        return QObject::connect(sender, signal, relay, SLOT(onBool(bool)));
    } else if constexpr (std::is_invocable_v<Fn, int> && std::is_same_v<decltype(std::function(fn)), std::function<void(int)>>) {
        relay->fnInt = std::forward<Fn>(fn);
        return QObject::connect(sender, signal, relay, SLOT(onInt(int)));
    } else if constexpr (std::is_invocable_v<Fn, double>) {
        relay->fnDouble = std::forward<Fn>(fn);
        return QObject::connect(sender, signal, relay, SLOT(onDouble(double)));
    } else {
        relay->fnInt = std::forward<Fn>(fn);
        return QObject::connect(sender, signal, relay, SLOT(onInt(int)));
    }
}

// ---------------------------------------------------------------------------
// Application entry points defined in generated `app_ui.inl` and runtime `Run`

/// Configure the Qt Quick Controls 2 style (also re-applied after
/// QApplication construction because desktop platform themes may override it).
void ConfigureQuickControlsStyle();
/// Install the native Linux/Qt desktop overlay host before `Host::Start` so
/// `bern::overlay::supported()` is true during engine startup.
void InstallOverlayHost();
/// Close and destroy all active desktop overlay windows during shutdown.
void UninstallOverlayHost();
/// Run the Qt 6 visual runtime (called by `bern_main.cpp`).
int Run(int argc, char** argv);
/// Alternative entry point accepting an explicit `AppDef` (used when `app_ui.inl` defines `static` entry points).
int Run(int argc, char** argv, AppDef appDef);

}  // namespace bern::qt
