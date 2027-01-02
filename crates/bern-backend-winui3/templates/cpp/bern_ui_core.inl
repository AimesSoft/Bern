// Bern runtime for Windows, XAML part 1 of 7: contexts, parents, the
// control registry, the flexible panel, styles and icons. Included once
// per front end inside a namespace that defines `xaml` (Microsoft::UI::Xaml
// for WinUI 3 or Windows::UI::Xaml for XAML Islands) and `kWinUI`.
// Generated build input; do not edit.

using winrt::Windows::Foundation::IInspectable;
using winrt::Windows::Foundation::Rect;
using winrt::Windows::Foundation::Size;
namespace controls = xaml::Controls;
namespace media = xaml::Media;

struct Ctx;
struct Parent;
struct Page;
struct Win;

using Get = std::function<Value(Ctx const&)>;
using Str = std::function<winrt::hstring(Ctx const&)>;
using Act = std::function<void(Ctx const&)>;
using Build = std::function<void(Parent const&, Ctx const&)>;
using Branch = std::function<std::optional<int>(Ctx const&)>;
using TextFn = std::function<winrt::hstring()>;

/// A writable session field bound to a control.
struct Field {
    int session = 0;
    int field = 0;
    bool operator==(Field const&) const = default;
};

/// What a window's close check found.
struct CloseCheck {
    bool needsConfirmation = false;
    winrt::hstring message;
    /// Runs the declared save command; closing waits for its result.
    std::function<void(Ctx const&, Done)> save;
};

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
    /// `chrome: unified`: in WinUI 3 the page header stands in the title bar.
    bool unified = false;
    /// `chrome: borderless`: no system title bar or window buttons, with
    /// non-interactive background dragging unless `hasDragArea` is set.
    bool borderless = false;
    /// Explicit `WindowDragArea` declared inside this window.
    bool hasDragArea = false;
    /// `always_on_top`: keeps the window floating above regular windows.
    Get alwaysOnTop;
    /// `hide_on_deactivate`: hide this window while the application is inactive.
    std::function<bool(Ctx const&)> hideOnDeactivate;
    /// `snap_to_edges`: magnetically snap floating windows to screen/taskbar edges when dragged.
    std::function<bool(Ctx const&)> snapToEdges;
    /// `multi: true`: allow multiple simultaneous instances keyed by `window.key`.
    bool multi = false;
    /// `skip_taskbar`: hide from taskbar and window switchers.
    bool skipTaskbar = false;
    /// `backdrop`: `"default"`/`""`, `"solid"`, `"acrylic"`, `"material"`.
    Get backdrop;
    /// Per-window `appearance`: `"system"`/`""`, `"light"`, `"dark"`.
    Get windowAppearance;
    /// Reactive height in DIPs (`height: <expr>`), anchored to the top edge.
    Get dynamicHeight;
    /// Persist and restore window position and width across opens.
    bool persistFrame = false;
    /// Seconds to wait after pointer leaves before `window.hovered` turns false.
    std::optional<double> hoverLeaveDelay;
    /// Host window id for an attached floating strip.
    std::string attachTo;
    /// `attach_edge`: 0 = none, 1 = top, 2 = bottom.
    int attachEdge = 0;
    /// Gap in DIPs between host window and attached strip.
    double attachGap = 0.0;
    /// Horizontal inset in DIPs on both sides relative to host window.
    double attachInset = 0.0;
    /// Click-through attached window (`WS_EX_TRANSPARENT`).
    bool passThrough = false;
    /// Show without stealing foreground focus (`WS_EX_NOACTIVATE`).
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
    /// `WindowSet(appearance:)`: "light", "dark" or "" for the system's.
    std::function<char const*(Ctx const&)> appearance;
    /// `WindowSet(icon:)`: an `.ico` beside the executable, or "" for the
    /// application's own (resource 1).
    std::function<std::wstring(Ctx const&)> icon;
    /// `WindowSet(font_family:)`: default font family across windows (`""` keeps platform default).
    Str fontFamily;
};

/// Everything the runtime needs to know about a generated application.
namespace StatusArea {
struct Menu;
inline HWND hwnd = nullptr;
inline void SetAppIcon(std::wstring const& file);
}

namespace MenuBarArea {
struct Builder;
struct Menu;
inline void Mount(Win& win, controls::MenuBar const& bar);
}

/// The `StatusItem`: its tooltip, and the application's items of its menu,
/// which the generated code adds each time the menu opens; `loginItem`
/// adds “Open at Login” to the menu; with `image` its icon is its own
/// picture (icon resources 2 and 3) instead of the application's; `source`
/// supplies a runtime or bundled image URL (falling back to `image` / app
/// icon when empty), tinted monochrome for the taskbar when `templated`
/// holds; `title` appends short display text to the tooltip; `panel` names
/// a window toggled anchored near the notification icon on primary click.
struct StatusItemDef {
    Str label;
    void (*menu)(Ctx const&, StatusArea::Menu&) = nullptr;
    bool loginItem = false;
    bool image = false;
    /// `shown`: whether it stands in the notification area now, the
    /// application staying there; none, always.
    bool (*shown)(Ctx const&) = nullptr;
    /// `source`: runtime `MediaSource` or declared image resource URL.
    std::function<std::optional<std::string>(Ctx const&)> source;
    /// `template`: tint `source` monochrome to match the taskbar theme.
    bool (*templated)(Ctx const&) = nullptr;
    /// `title`: optional short text appended to the tooltip when non-empty.
    Str title;
    /// `panel`: `Window` id to toggle anchored near the icon on primary click.
    std::string panel;
};

/// The `MenuBar`: the application's menus in the window's native `MenuBar`.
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

inline AppDef const* app = nullptr;

// ---------------------------------------------------------------------------
// Contexts

struct LocalVar {
    std::string name;
    std::function<Value()> get;
    std::shared_ptr<LocalVar const> next;
};

/// What a component body reads: its window, the window's drafts, the
/// component name for control targets, the row key inside lists, local
/// variables, the page whose header shows titles, back and tools, and the
/// enclosing navigation.
namespace B {
struct SidebarRegistry;
struct TabsRegistry;
struct StaggerClock;
struct ScrollInfo;
struct RailPanel;
struct SceneRoom;
}

/// The keys of the repeated rows a control is in, outermost first.
struct RowKeys {
    std::function<std::string()> key;
    std::shared_ptr<RowKeys const> outer;
};

/// Where elements on a `Rail` go: the rail's panel, along which axis, and
/// which point of each sits at its fraction.
struct RailInfo {
    bool vertical = false;
    std::string anchor = "center";
    B::RailPanel* panel = nullptr;
    controls::Panel element{nullptr};
};

namespace B {
struct Paint;
struct SceneRoom;
struct ScrollInfo;
struct SidebarRegistry;
struct StaggerClock;
struct TabsRegistry;
}

/// Native Windows caption-button metrics in DIPs (Standard title bar).
inline constexpr double kTitleBarButtonWidth = 46.0;
inline constexpr double kTitleBarButtonHeight = 32.0;
inline constexpr double kTitleBarIconSize = 12.0;

/// Linked chain of active visibility cells for nested navigation / kept-alive
/// pages (`Navigation`, `Tabs`, `SplitView` detail match).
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

/// Tracks image frames and scrollable virtualized list panels inside a kept-alive
/// page or reusable hidden window so hidden surfaces and virtualized item trees
/// can be reclaimed while keeping layout shells, scroll positions, and reactive
/// bindings intact for sub-millisecond hot return.
struct PageSurfaceRegistry {
    struct Slot {
        uint64_t token = 0;
        winrt::weak_ref<controls::Grid> frame;
        std::function<void()> trim;
        std::function<void()> restore;
    };
    struct ListSlot {
        uint64_t token = 0;
        winrt::weak_ref<controls::Panel> panel;
        std::function<void()> trim;
        std::function<void()> restore;
    };
    uint64_t nextToken = 1;
    bool trimmed = false;
    std::vector<Slot> slots;
    std::vector<ListSlot> listSlots;
    std::deque<Slot> pendingRestore;

    uint64_t Register(controls::Grid const& frame, std::function<void()> trim, std::function<void()> restore) {
        uint64_t id = nextToken++;
        slots.push_back(Slot{id, winrt::make_weak(frame), std::move(trim), std::move(restore)});
        return id;
    }

    void Unregister(uint64_t token) {
        auto match = [token](Slot const& s) { return s.token == token || !s.frame.get(); };
        std::erase_if(slots, match);
        std::erase_if(pendingRestore, match);
    }

    uint64_t RegisterList(controls::Panel const& panel, std::function<void()> trim, std::function<void()> restore) {
        uint64_t id = nextToken++;
        listSlots.push_back(ListSlot{id, winrt::make_weak(panel), std::move(trim), std::move(restore)});
        return id;
    }

    void UnregisterList(uint64_t token) {
        std::erase_if(listSlots, [token](ListSlot const& s) { return s.token == token || !s.panel.get(); });
    }

    void Trim() {
        trimmed = true;
        pendingRestore.clear();
        std::erase_if(slots, [](Slot const& s) { return !s.frame.get(); });
        auto snapshot = slots;
        for (auto const& s : snapshot) {
            if (s.frame.get() && s.trim) s.trim();
        }
        std::erase_if(listSlots, [](ListSlot const& s) { return !s.panel.get(); });
        auto listSnapshot = listSlots;
        for (auto const& s : listSnapshot) {
            if (s.panel.get() && s.trim) s.trim();
        }
    }

    bool BeginRestore() {
        if (!trimmed) return !pendingRestore.empty();
        trimmed = false;
        std::erase_if(listSlots, [](ListSlot const& s) { return !s.panel.get(); });
        auto listSnapshot = listSlots;
        for (auto const& s : listSnapshot) {
            if (s.panel.get() && s.restore) s.restore();
        }
        std::erase_if(slots, [](Slot const& s) { return !s.frame.get(); });
        pendingRestore.assign(slots.begin(), slots.end());
        return !pendingRestore.empty();
    }

    bool RestoreSlice(double budgetMs = 1.0) {
        if (trimmed) {
            pendingRestore.clear();
            return true;
        }
        double startMs = bern::QpcMillis();
        size_t done = 0;
        while (!pendingRestore.empty()) {
            if (done > 0 && (bern::QpcMillis() - startMs) >= budgetMs) return false;
            auto slot = std::move(pendingRestore.front());
            pendingRestore.pop_front();
            if (slot.frame.get() && slot.restore) {
                slot.restore();
                ++done;
            }
        }
        return true;
    }

    void Clear() {
        trimmed = false;
        pendingRestore.clear();
        slots.clear();
        listSlots.clear();
    }
};

struct Ctx {
    Win* win = nullptr;
    std::string comp;
    std::shared_ptr<RowKeys const> keys;
    std::shared_ptr<LocalVar const> locals;
    std::shared_ptr<Page> page;
    bool toolbar = false;
    /// Whether controls built in this context sit in the window's title-bar
    /// strip alongside the native caption buttons.
    bool inTitleBar = false;
    /// Whether this content sits inside a navigation shell (`SplitView` /
    /// `Tabs`) or a detached overlay (`Modal` / `BottomSheet` / popover),
    /// where nested `Stack` layers must not take over the window title bar.
    bool inShell = false;
    /// Whether this content sits inside an active window-level `under_bars`
    /// or covering layer, where nested `Stack` containers must not push
    /// children back down below the title bar.
    bool inUnderBars = false;
    /// Whether an enclosing `Tooltip` owns the hover tip for controls here.
    bool hasTooltip = false;
    std::optional<Field> nav;
    std::shared_ptr<ShownLink const> shown;
    std::shared_ptr<PageSurfaceRegistry> pageSurfaces;
    /// `appearance:` of the part this content is in, for its popups.
    std::string appearance;
    /// Base shadows inherited from enclosing surfaceless `Stack` containers.
    std::vector<std::array<double, 3>> shadows;
    /// Base foreground inherited from enclosing styled `Stack` containers.
    std::shared_ptr<B::Paint const> foreground;
    std::shared_ptr<B::SidebarRegistry> sidebar;
    std::shared_ptr<B::TabsRegistry> tabs;
    std::shared_ptr<RailInfo const> rail;
    /// The stagger of the container being built, for its direct children.
    std::shared_ptr<B::StaggerClock> clock;
    /// The scroll view this content is in.
    std::shared_ptr<B::ScrollInfo> scroll;
    /// The `ScaleBox` scene this content is a layer of, whose room a layer
    /// that bleeds reaches into; none inside a layer.
    std::shared_ptr<B::SceneRoom> scene;

    /// Engine state field, recording a dependency.
    Value Engine(int field) const { return Host::EngineValue(field); }
    /// A field of the window's session drafts, recording a dependency.
    Value Session(int session, int field) const;
    /// A local variable: a component parameter, row variable or pattern
    /// binding.
    Value Local(std::string_view name) const {
        for (auto local = locals.get(); local; local = local->next.get())
            if (local->name == name) return local->get();
        return Value::Unit();
    }

    /// The context of a referenced component: its own name and parameters,
    /// evaluated in this context.
    Ctx Child(std::string component, std::initializer_list<std::pair<char const*, Get>> parameters = {}) const {
        auto parent = *this;
        std::shared_ptr<LocalVar const> next;
        for (auto const& [name, get] : parameters)
            next = std::make_shared<LocalVar const>(LocalVar{name, [parent, get] { return get(parent); }, next});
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
    Ctx WithPage(std::shared_ptr<Page> header) const { auto child = *this; child.page = std::move(header); return child; }
    Ctx Toolbar() const { auto child = *this; child.toolbar = true; return child; }
    Ctx TitleBar() const { auto child = *this; child.inTitleBar = true; return child; }
    Ctx WithShell() const { auto child = *this; child.inShell = true; return child; }
    Ctx WithTooltip() const { auto child = *this; child.hasTooltip = true; return child; }
    Ctx WithoutTooltip() const { auto child = *this; child.hasTooltip = false; return child; }
    Ctx WithNav(Field path) const { auto child = *this; child.nav = path; return child; }
    Ctx WithShown(Cell<bool> cell) const {
        auto child = *this;
        child.shown = std::make_shared<ShownLink const>(ShownLink{std::move(cell), shown});
        return child;
    }
    Ctx WithPageSurfaces(std::shared_ptr<PageSurfaceRegistry> surfaces) const {
        auto child = *this;
        child.pageSurfaces = std::move(surfaces);
        return child;
    }

    /// Whether this content is showing; content under a pushed destination or
    /// collapsed kept-alive page is not.
    bool Shown() const { return IsShownTracked(shown); }
    bool PeekShown() const { return IsShownPeeked(shown); }

    /// The control target of `id`: `component.id`, with the key of every
    /// repeated row it is in, outermost first, through components too.
    std::string Target(std::string_view id) const {
        std::vector<std::string> rows;
        for (auto row = keys.get(); row; row = row->outer.get()) rows.push_back(row->key());
        auto target = comp + "." + std::string(id);
        for (auto row = rows.rbegin(); row != rows.rend(); ++row) target += "[" + *row + "]";
        return target;
    }

    /// `window.idle`, `window.compact` and the window's other sizes.
    Value WindowFlag(std::string_view name) const;
    /// `players.<id>.<field>`: the hub's state of the player, as this
    /// front end last received it.
    Value Player(std::string_view player, std::string_view field) const;

    Value Read(Field field) const;
    Value Peek(Field field) const;
    bool Write(Field field, Value const& value) const;
};

// ---------------------------------------------------------------------------
// What `style!` declares, as the generated tables describe it

namespace B {

/// A spring of `style!`: undamped period in seconds and damping ratio.
struct Motion {
    double period = 0.45;
    double damping = 1.0;
};

/// A color: a semantic role such as `accent`, or a pair of sRGB colors for
/// the light and dark appearance. Neither is a gap of a pattern.
struct Paint {
    char const* role = nullptr;
    uint32_t light = 0, dark = 0;
    bool fixed = false;
    Paint() = default;
    Paint(char const* name) : role(name) {}
    Paint(std::nullptr_t, uint32_t lightColor, uint32_t darkColor) : light(lightColor), dark(darkColor), fixed(true) {}
    bool Given() const { return role || fixed; }
};

/// How an element appears or disappears.
struct Transition {
    /// `Grow` scales along one axis from nothing, `edge` holding still;
    /// `Move` comes in from beyond `edge`, its whole size away, unfaded.
    enum Kind { Fade, Pop, Slide, Grow, Move };
    Kind kind = Fade;
    double from = 0.8;
    char const* edge = "bottom";
    double distance = 16;
    Motion const* motion = nullptr;
};

/// A band of a pattern: `width` units of `color` at `opacity`, or a gap.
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

/// A control kind's (and variant's) style: the base look, each state's,
/// the corner, padding and size, and the motion back to rest.
struct StyleDef {
    Look base;
    std::optional<Look> hover, pressed, selected, focus, disabled;
    std::optional<double> corner, padding;
    char const* size = nullptr;
    /// Whether the style draws the control's colors instead of the
    /// platform's.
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
    double Now(Ctx const& ctx) const;
};

/// Children of a reflowing panel slide from where they were to where
/// layout puts them now (in the motion part).
inline void Reflow(xaml::UIElement const& child, float dx, float dy, Motion const* motion);

}

// ---------------------------------------------------------------------------
// Pages

/// A page with a header: titles, back actions, title widgets and tools
/// registered by what it shows. The innermost registration wins.
struct Page : std::enable_shared_from_this<Page> {
    template <class T> struct Entry {
        int64_t id = 0;
        T value;
        std::shared_ptr<ShownLink const> shown;
    };
    std::vector<Entry<TextFn>> titles;
    std::vector<Entry<std::function<void()>>> backs;
    std::vector<Entry<xaml::UIElement>> titleWidgets;
    std::vector<std::pair<int64_t, std::shared_ptr<ShownLink const>>> hidden;
    int64_t next = 1;
    controls::StackPanel tools;
    /// Toolbar items at the leading end, after the way back.
    controls::StackPanel leadingTools;
    bern::Version version;
    /// The window, whose immersive state hides the header.
    Win* win = nullptr;
    /// Whether this page's header sits in the window's title-bar strip
    /// alongside the native caption buttons (e.g. a covering overlay page).
    bool inTitleBar = false;

    Page() {
        tools.Orientation(controls::Orientation::Horizontal);
        tools.Spacing(4);
        leadingTools.Orientation(controls::Orientation::Horizontal);
        leadingTools.Spacing(4);
    }

    void WatchShown(std::shared_ptr<ShownLink const> const& shown) {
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

    template <class T> void Register(std::vector<Entry<T>> Page::*member, T item, std::shared_ptr<ShownLink const> shown = nullptr) {
        auto id = next++;
        (this->*member).push_back(Entry<T>{id, std::move(item), shown});
        version.Bump();
        WatchShown(shown);
        Reactive::OnCleanup([self = shared_from_this(), member, id] {
            std::erase_if(self.get()->*member, [id](auto const& entry) { return entry.id == id; });
            self->version.Bump();
        });
    }

    void PushTitle(TextFn title, std::shared_ptr<ShownLink const> shown = nullptr) { Register(&Page::titles, std::move(title), std::move(shown)); }
    void PushBack(std::function<void()> back, std::shared_ptr<ShownLink const> shown = nullptr) { Register(&Page::backs, std::move(back), std::move(shown)); }
    void PushTitleWidget(xaml::UIElement widget, std::shared_ptr<ShownLink const> shown = nullptr) {
        Register(&Page::titleWidgets, std::move(widget), std::move(shown));
    }

    /// Hide this page's header while the current scope lasts, for content
    /// that brings headers of its own.
    void HideHeader(std::shared_ptr<ShownLink const> shown = nullptr) {
        auto id = next++;
        hidden.emplace_back(id, shown);
        version.Bump();
        WatchShown(shown);
        Reactive::OnCleanup([self = shared_from_this(), id] {
            std::erase_if(self->hidden, [id](auto const& entry) { return entry.first == id; });
            self->version.Bump();
        });
    }

    /// A holder for toolbar items, at the trailing end or after the way
    /// back (`leading`), removed when the current scope ends.
    controls::StackPanel AddTools(bool leading = false) {
        controls::StackPanel holder;
        holder.Orientation(controls::Orientation::Horizontal);
        holder.Spacing(inTitleBar ? 0 : 4);
        auto into = leading ? leadingTools : tools;
        into.Children().Append(holder);
        version.Bump();
        Reactive::OnCleanup([self = shared_from_this(), holder, into] {
            uint32_t index;
            if (into.Children().IndexOf(holder, index)) into.Children().RemoveAt(index);
            self->version.Bump();
        });
        return holder;
    }

    std::optional<winrt::hstring> Title() const {
        for (auto it = titles.rbegin(); it != titles.rend(); ++it)
            if (IsShownPeeked(it->shown)) return it->value();
        return std::nullopt;
    }
    std::function<void()> Back() const {
        for (auto it = backs.rbegin(); it != backs.rend(); ++it)
            if (IsShownPeeked(it->shown)) return it->value;
        return nullptr;
    }
    xaml::UIElement TitleWidget() const {
        for (auto it = titleWidgets.rbegin(); it != titleWidgets.rend(); ++it)
            if (IsShownPeeked(it->shown)) return it->value;
        return nullptr;
    }
    bool HeaderHidden() const {
        for (auto const& entry : hidden)
            if (IsShownPeeked(entry.second)) return true;
        return false;
    }
    static bool HasVisibleTools(controls::Panel const& panel) {
        for (auto const& child : panel.Children()) {
            if (child.Visibility() != xaml::Visibility::Visible) continue;
            if (auto holder = child.try_as<controls::Panel>(); holder && holder.Children().Size() > 0) return true;
        }
        return false;
    }
    bool HasLeadingTools() const { return HasVisibleTools(leadingTools); }
    bool HasTools() const { return HasVisibleTools(tools); }
    /// Whether the leading/title part of the header has anything to show
    /// (excluding trailing `tools`, which move to `TitleBar.RightHeader` in
    /// unified windows).
    bool HasHeaderContent() const {
        return Back() || TitleWidget() || HasLeadingTools() || !Title().value_or(L"").empty();
    }
    /// Whether the header has nothing to show.
    bool HeaderEmpty() const { return !HasHeaderContent() && !HasTools(); }
};

// ---------------------------------------------------------------------------
// The flexible panel. Content stacks along one axis, as StackPanel does,
// but filling children share the free space along it, as boxes do on the
// other targets: spacers in rows, and scrolling forms, split views and
// navigation in columns. A column with a filling child fills in turn.
// Roles travel in `Tag`: "bern-fill", "bern-spacer", "bern-column",
// "bern-row".

inline winrt::hstring RoleOf(xaml::UIElement const& element) {
    if (auto framework = element.try_as<xaml::FrameworkElement>())
        if (auto tag = framework.Tag()) return winrt::unbox_value_or<winrt::hstring>(tag, L"");
    return L"";
}

inline void SetRole(xaml::FrameworkElement const& element, wchar_t const* role) { element.Tag(winrt::box_value(role)); }
inline void MarkFill(xaml::FrameworkElement const& element) { SetRole(element, L"bern-fill"); }
/// Marks a control that keeps its own width, such as a button: a column
/// that stretches its children leaves it at its leading edge.
inline void KeepWidth(xaml::FrameworkElement const& element) {
    if (RoleOf(element).empty()) SetRole(element, L"bern-own-width");
}

/// Marks a column that takes the whole width it is given, whatever it
/// holds: an adaptive layout, which judges the layout size by it.
inline void MarkFullWidth(controls::Panel const& column) {
    column.Resources().Insert(winrt::box_value(L"bern.wide"), winrt::box_value(true));
}

inline bool FullWidth(xaml::UIElement const& column) {
    auto panel = column.try_as<controls::Panel>();
    return panel && panel.Resources().HasKey(winrt::box_value(L"bern.wide"));
}

/// The element a wrapper (`bern-wrap`, made for motion, placement or
/// styles) holds, or the element itself.
inline xaml::UIElement Unwrapped(xaml::UIElement element) {
    while (element && RoleOf(element) == L"bern-wrap") {
        auto children = element.as<controls::Panel>().Children();
        if (children.Size() == 0) break;
        element = children.GetAt(children.Size() - 1);
    }
    return element;
}

/// The element of a control's template named `name`, once it is loaded.
inline xaml::FrameworkElement TemplatePart(xaml::DependencyObject const& node, wchar_t const* name) {
    auto count = media::VisualTreeHelper::GetChildrenCount(node);
    for (int32_t i = 0; i < count; ++i) {
        auto child = media::VisualTreeHelper::GetChild(node, i);
        if (auto element = child.try_as<xaml::FrameworkElement>(); element && element.Name() == name) return element;
        if (auto found = TemplatePart(child, name)) return found;
    }
    return nullptr;
}

/// A wrapper around `inner`: one cell that takes the inner element's size
/// and its role in rows and columns.
inline controls::Grid Wrap(xaml::UIElement const& inner) {
    controls::Grid wrapper;
    SetRole(wrapper, L"bern-wrap");
    if (auto framework = inner.try_as<xaml::FrameworkElement>()) {
        wrapper.HorizontalAlignment(framework.HorizontalAlignment());
        wrapper.VerticalAlignment(framework.VerticalAlignment());
    }
    wrapper.Children().Append(inner);
    return wrapper;
}

/// The role of an element that holds `inner` alone, such as a button with
/// content: it fills the way the inner element does.
inline void Mirror(xaml::FrameworkElement const& holder, xaml::UIElement const& inner);

/// Whether `element` is a backdrop among a stack's layers: a rail or a
/// canvas without a size, which take the size of the other layers and do
/// not make the stack fill.
inline bool Backdrop(xaml::UIElement const& element) {
    auto role = std::wstring_view(RoleOf(Unwrapped(element)));
    return role.starts_with(L"bern-rail") || role == L"bern-canvas";
}

/// Whether `element` was given its height (or width): then it keeps it,
/// whatever it holds.
inline bool Sized(xaml::UIElement const& element, bool height) {
    auto framework = Unwrapped(element).try_as<xaml::FrameworkElement>();
    return framework && !std::isnan(height ? framework.Height() : framework.Width());
}

/// Whether `element` takes free height in a column: what fills, and rows
/// and columns holding something that does (a spacer fills a row only
/// along it), unless it was given its height.
inline bool FillsColumn(xaml::UIElement const& element) {
    if (Sized(element, true)) return false;
    if (RoleOf(element) == L"bern-wrap") return FillsColumn(Unwrapped(element));
    auto role = RoleOf(element);
    if (role == L"bern-fill" || role == L"bern-canvas" || role == L"bern-spacer" || role == L"bern-fill-height" || role == L"bern-layers-h" || role == L"bern-layers-wh" ||
        role == L"bern-rail-h" || role == L"bern-rail-wh")
        return true;
    if (role == L"bern-column" || role == L"bern-row")
        for (auto child : element.as<controls::Panel>().Children()) {
            if (child.Visibility() != xaml::Visibility::Visible) continue;
            if (role == L"bern-row" && RoleOf(Unwrapped(child)) == L"bern-spacer") continue;
            if (FillsColumn(child)) return true;
        }
    return false;
}

/// Whether `element` takes free width in a row: spacers, what fills both
/// ways or across, and rows and columns holding something that does,
/// unless it was given its width.
inline bool FillsRow(xaml::UIElement const& element) {
    if (Sized(element, false)) return false;
    auto inner = Unwrapped(element);
    auto role = RoleOf(inner);
    if (role == L"bern-spacer" || role == L"bern-fill" || role == L"bern-canvas" || role == L"bern-fill-width" || role == L"bern-native" || role == L"bern-layers-w" || role == L"bern-layers-wh" ||
        role == L"bern-rail-w" || role == L"bern-rail-wh")
        return true;
    if (role == L"bern-column" && FullWidth(inner)) return true;
    if (role == L"bern-column" || role == L"bern-row")
        for (auto child : inner.as<controls::Panel>().Children()) {
            if (child.Visibility() != xaml::Visibility::Visible) continue;
            if (role == L"bern-column" && RoleOf(Unwrapped(child)) == L"bern-spacer") continue;
            if (FillsRow(child)) return true;
        }
    return false;
}

/// Whether `element` takes free room along a row (a column when not
/// `horizontal`) only through `Spacer`s inside it: what it holds still has
/// a length of its own.
inline bool Spaced(xaml::UIElement const& element, bool horizontal) {
    auto inner = Unwrapped(element);
    auto role = std::wstring(RoleOf(inner));
    bool along = role == (horizontal ? L"bern-row" : L"bern-column");
    bool across = role == (horizontal ? L"bern-column" : L"bern-row");
    if ((!along && !across && !role.starts_with(L"bern-layers")) || (horizontal && FullWidth(inner))) return false;
    bool spaced = false;
    for (auto child : inner.as<controls::Panel>().Children()) {
        if (child.Visibility() != xaml::Visibility::Visible) continue;
        if (RoleOf(Unwrapped(child)) == L"bern-spacer") {
            spaced = spaced || along;
        } else if (horizontal ? FillsRow(child) : FillsColumn(child)) {
            if (!Spaced(child, horizontal)) return false;
            spaced = true;
        }
    }
    return spaced;
}

/// The role of an element that holds `inner` alone, such as a button with
/// content: it fills the way the inner element does.
inline void Mirror(xaml::FrameworkElement const& holder, xaml::UIElement const& inner) {
    bool across = FillsRow(inner), down = FillsColumn(inner);
    if (across && down) SetRole(holder, L"bern-fill");
    else if (across) SetRole(holder, L"bern-fill-width");
    else if (down) SetRole(holder, L"bern-fill-height");
}

/// Where a reflowing panel put its children last, to slide them from there.
struct Places {
    std::vector<std::pair<xaml::UIElement, winrt::Windows::Foundation::Point>> last;

    void Arranged(B::Motion const* motion, std::vector<std::pair<xaml::UIElement, winrt::Windows::Foundation::Point>> now) {
        if (motion) {
            for (auto const& [child, at] : now) {
                for (auto const& [before, was] : last) {
                    if (before != child) continue;
                    float dx = was.X - at.X, dy = was.Y - at.Y;
                    if (std::abs(dx) >= 0.5f || std::abs(dy) >= 0.5f) B::Reflow(child, dx, dy, motion);
                    break;
                }
            }
        }
        last = std::move(now);
    }
};

/// How a panel of Bern's lets its children reflow, kept with the panel.
struct ReflowHolder : winrt::implements<ReflowHolder, IInspectable> {
    std::function<void(B::Motion const*)> set;
};

inline void KeepReflow(controls::Panel const& panel, std::function<void(B::Motion const*)> set) {
    auto holder = winrt::make_self<ReflowHolder>();
    holder->set = std::move(set);
    panel.Resources().Insert(winrt::box_value(L"bern.reflow"), holder.as<IInspectable>());
}

/// Let the children of `panel`, a panel of Bern's, reflow with `motion`.
inline void SetReflow(controls::Panel const& panel, B::Motion const* motion) {
    auto key = winrt::box_value(L"bern.reflow");
    auto resources = panel.Resources();
    if (resources.HasKey(key)) winrt::get_self<ReflowHolder>(resources.Lookup(key))->set(motion);
}

/// Where the first line of text in `element` sits, from its top: the
/// first text block below it, through containers; nothing without text.
inline std::optional<float> BaselineOf(xaml::UIElement const& element) {
    if (auto text = element.try_as<controls::TextBlock>()) return static_cast<float>(text.BaselineOffset());
    int32_t count = media::VisualTreeHelper::GetChildrenCount(element);
    for (int32_t i = 0; i < count; ++i) {
        auto child = media::VisualTreeHelper::GetChild(element, i).try_as<xaml::UIElement>();
        if (!child || child.Visibility() != xaml::Visibility::Visible) continue;
        if (auto below = BaselineOf(child)) {
            try {
                auto at = child.TransformToVisual(element).TransformPoint(winrt::Windows::Foundation::Point{0, 0});
                return at.Y + *below;
            } catch (winrt::hresult_error const&) {
                return *below;
            }
        }
    }
    return std::nullopt;
}

/// Whether `element` gives up width when its row is too narrow: text and
/// stacks holding it (including styled `Stack` layers wrapped in a
/// `ContentControl` holder), but not controls or what was given its width.
inline bool Yields(xaml::UIElement const& element) {
    if (Sized(element, false)) return false;
    auto inner = Unwrapped(element);
    auto selfRole = RoleOf(inner);
    if (inner.try_as<controls::TextBlock>() || selfRole == L"bern-skeleton-bar" || selfRole == L"bern-text-box") return true;
    if (selfRole == L"bern-colored") {
        if (auto presenter = inner.try_as<controls::ContentPresenter>()) {
            if (auto content = presenter.Content().try_as<xaml::UIElement>()) {
                return content.Visibility() == xaml::Visibility::Visible && Yields(content);
            }
        }
        return false;
    }
    if (auto holder = inner.try_as<controls::ContentControl>()) {
        if (inner.try_as<controls::Primitives::ButtonBase>() || inner.try_as<controls::ScrollViewer>()) return false;
        if (auto content = holder.Content().try_as<xaml::UIElement>()) {
            auto innerRole = std::wstring(RoleOf(Unwrapped(content)));
            if (content.Visibility() == xaml::Visibility::Visible && innerRole.starts_with(L"bern-layers")) {
                return Yields(content);
            }
        }
        return false;
    }
    auto role = std::wstring(selfRole);
    if (role != L"bern-column" && role != L"bern-row" && !role.starts_with(L"bern-layers")) return false;
    for (auto child : inner.as<controls::Panel>().Children())
        if (child.Visibility() == xaml::Visibility::Visible && Yields(child)) return true;
    return false;
}

struct FlexPanel : controls::PanelT<FlexPanel> {
    bool horizontal = false;
    double spacing = 8;
    xaml::Thickness padding{0, 0, 0, 0};
    B::Motion const* reflow = nullptr;
    Places places;
    /// A row on the baseline: children move down so their first lines of
    /// text share one baseline; `extra` is the height that takes.
    bool baseline = false;
    float extra = 0;
    /// A column as tall as its content, a modal's without a height: what
    /// fills it (a scroll view, a spacer) is as tall as its own content,
    /// until the column has less room than that.
    bool fits = false;
    /// The length each filling child starts from, in order: its own for a
    /// stack that fills only through spacers inside it, beside a spacer of
    /// this panel, and none for the others.
    std::vector<float> kept;

    /// The lengths of the filling children sharing `free`: what each keeps
    /// and an equal part of what is left. With too little room spacers
    /// take nothing, and what is kept shrinks in proportion.
    std::vector<float> Shares(float free) const {
        auto lengths = kept;
        float wanted = 0;
        for (float length : kept) wanted += length;
        if (wanted >= free) {
            if (wanted > 0) for (float& length : lengths) length *= free / wanted;
            return lengths;
        }
        float spare = (free - wanted) / static_cast<float>(kept.size());
        for (float& length : lengths) length += spare;
        return lengths;
    }

    bool Fills(xaml::UIElement const& child) const {
        if (horizontal) return FillsRow(child);
        return FillsColumn(child);
    }

    float Main(Size s) const { return horizontal ? s.Width : s.Height; }
    float Cross(Size s) const { return horizontal ? s.Height : s.Width; }
    Size Make(float main, float cross) const { return horizontal ? Size{main, cross} : Size{cross, main}; }

    /// Where a child given a side across larger than the room goes: it is
    /// measured and placed with that side, overflowing as its alignment
    /// says (evenly when centered), as on the other targets, rather than
    /// being clipped to the room; the panel does not grow for it. Returns
    /// the offset and the side.
    std::pair<float, float> Across(xaml::UIElement const& child, float room) const {
        auto framework = Unwrapped(child).try_as<xaml::FrameworkElement>();
        double given = framework ? (horizontal ? framework.Height() : framework.Width()) : NAN;
        if (std::isnan(given) || given <= room) return {0.0f, room};
        float side = static_cast<float>(given), over = side - room;
        auto placed = child.try_as<xaml::FrameworkElement>();
        if (!placed) return {-over / 2, side};
        if (horizontal) {
            auto align = placed.VerticalAlignment();
            return {align == xaml::VerticalAlignment::Top ? 0.0f : align == xaml::VerticalAlignment::Bottom ? -over : -over / 2, side};
        }
        auto align = placed.HorizontalAlignment();
        return {align == xaml::HorizontalAlignment::Left ? 0.0f : align == xaml::HorizontalAlignment::Right ? -over : -over / 2, side};
    }

    Size MeasureOverride(Size available) {
        if (fits && !horizontal && !std::isinf(available.Height)) {
            auto natural = Measured(Size{available.Width, INFINITY});
            if (natural.Height <= available.Height) return natural;
        }
        return Measured(available);
    }

    Size Measured(Size available) {
        Size inner{(std::max)(0.0f, available.Width - static_cast<float>(padding.Left + padding.Right)),
            (std::max)(0.0f, available.Height - static_cast<float>(padding.Top + padding.Bottom))};
        float space = Main(inner), cross = Cross(inner), used = 0, thickness = 0, filled = 0;
        int visible = 0, filling = 0;
        for (auto child : Children()) {
            if (child.Visibility() != xaml::Visibility::Visible) continue;
            ++visible;
            if (Fills(child)) { ++filling; continue; }
            child.Measure(Make(INFINITY, Across(child, cross).second));
            used += Main(child.DesiredSize());
            thickness = (std::max)(thickness, (std::min)(Cross(child.DesiredSize()), cross));
        }
        float gaps = static_cast<float>(spacing) * (std::max)(0, visible - 1);
        // Too wide for its room: text gives way, as a stack's text wraps or
        // truncates on the other targets, so controls keep their size; with
        // one spacer, yielding words before it give way before what trails it.
        if (horizontal && !std::isinf(space) && used + gaps > space) {
            int spacerCount = 0, spacerAt = -1, index = 0;
            for (auto child : Children()) {
                if (child.Visibility() == xaml::Visibility::Visible && RoleOf(Unwrapped(child)) == L"bern-spacer") {
                    ++spacerCount;
                    spacerAt = index;
                }
                ++index;
            }
            float leadingYielding = 0, trailingYielding = 0;
            index = 0;
            for (auto child : Children()) {
                if (child.Visibility() == xaml::Visibility::Visible && !Fills(child) && Yields(child)) {
                    if (spacerCount == 1 && index < spacerAt) leadingYielding += Main(child.DesiredSize());
                    else trailingYielding += Main(child.DesiredSize());
                }
                ++index;
            }
            float over = used + gaps - space;
            if (leadingYielding + trailingYielding > 0) {
                float leadingCut = leadingYielding > 0 ? (std::min)(over, leadingYielding) : 0.0f;
                float trailingCut = leadingYielding > 0 ? (std::max)(0.0f, over - leadingYielding) : over;
                used = 0;
                index = 0;
                for (auto child : Children()) {
                    if (child.Visibility() != xaml::Visibility::Visible || Fills(child)) { ++index; continue; }
                    if (Yields(child)) {
                        float own = Main(child.DesiredSize());
                        bool before = leadingYielding > 0 && index < spacerAt;
                        float pool = before ? leadingYielding : trailingYielding;
                        float cut = before ? leadingCut : trailingCut;
                        if (pool > 0 && cut > 0)
                            child.Measure(Make((std::max)(0.0f, own - cut * own / pool), Across(child, cross).second));
                    }
                    used += Main(child.DesiredSize());
                    thickness = (std::max)(thickness, (std::min)(Cross(child.DesiredSize()), cross));
                    ++index;
                }
            }
        }
        float free = std::isinf(space) ? INFINITY : (std::max)(0.0f, space - used - gaps);
        bool spacers = false;
        for (auto child : Children())
            spacers = spacers || (child.Visibility() == xaml::Visibility::Visible && RoleOf(Unwrapped(child)) == L"bern-spacer");
        kept.clear();
        for (auto child : Children()) {
            if (child.Visibility() != xaml::Visibility::Visible || !Fills(child)) continue;
            float own = 0;
            if (spacers && Spaced(child, horizontal)) {
                child.Measure(Make(INFINITY, Across(child, cross).second));
                own = Main(child.DesiredSize());
            }
            kept.push_back(own);
        }
        auto shares = Shares(free);
        size_t next = 0;
        for (auto child : Children()) {
            if (child.Visibility() != xaml::Visibility::Visible || !Fills(child)) continue;
            child.Measure(Make(shares[next++], Across(child, cross).second));
            filled += Main(child.DesiredSize());
            thickness = (std::max)(thickness, (std::min)(Cross(child.DesiredSize()), cross));
        }
        float main = filling > 0 && !std::isinf(space) ? space : used + gaps + filled;
        // What is longer than the room runs past its end, as a SwiftUI
        // stack in a frame of that size does: asking for more would have
        // XAML clip the panel to its room, across as well.
        if (!std::isinf(space)) main = (std::min)(main, space);
        if (baseline && horizontal) thickness += extra;
        auto size = Make(main, thickness);
        return Size{size.Width + static_cast<float>(padding.Left + padding.Right), size.Height + static_cast<float>(padding.Top + padding.Bottom)};
    }

    Size ArrangeOverride(Size final) {
        Size inner{(std::max)(0.0f, final.Width - static_cast<float>(padding.Left + padding.Right)),
            (std::max)(0.0f, final.Height - static_cast<float>(padding.Top + padding.Bottom))};
        float space = Main(inner), cross = Cross(inner), used = 0;
        int visible = 0, filling = 0;
        for (auto child : Children()) {
            if (child.Visibility() != xaml::Visibility::Visible) continue;
            ++visible;
            if (Fills(child)) ++filling;
            else used += Main(child.DesiredSize());
        }
        float gaps = static_cast<float>(spacing) * (std::max)(0, visible - 1);
        kept.resize(filling);
        auto shares = Shares((std::max)(0.0f, space - used - gaps));
        size_t next = 0;
        float position = 0;
        std::vector<std::pair<xaml::UIElement, winrt::Windows::Foundation::Point>> now;
        std::vector<std::pair<xaml::UIElement, Rect>> placed;
        for (auto child : Children()) {
            if (child.Visibility() != xaml::Visibility::Visible) {
                child.Arrange(Rect{0, 0, 0, 0});
                continue;
            }
            float length = Fills(child) ? shares[next++] : Main(child.DesiredSize());
            auto left = static_cast<float>(padding.Left), top = static_cast<float>(padding.Top);
            auto [offset, side] = Across(child, cross);
            Rect rect = horizontal ? Rect{left + position, top + offset, length, side} : Rect{left + offset, top + position, side, length};
            child.Arrange(rect);
            placed.emplace_back(child, rect);
            if (reflow) now.emplace_back(child, winrt::Windows::Foundation::Point{rect.X, rect.Y});
            position += length + static_cast<float>(spacing);
        }
        if (baseline && horizontal) {
            // Once arranged, each child's first baseline is known: move the
            // others down to the lowest.
            std::vector<std::optional<float>> lines;
            float lowest = 0;
            for (auto const& [child, rect] : placed) {
                lines.push_back(BaselineOf(child));
                if (lines.back()) lowest = (std::max)(lowest, *lines.back());
            }
            float needed = 0;
            for (size_t i = 0; i < placed.size(); ++i) {
                auto [child, rect] = placed[i];
                float shift = lines[i] ? lowest - *lines[i] : 0;
                if (shift > 0.5f) {
                    rect.Y += shift;
                    child.Arrange(rect);
                }
                needed = (std::max)(needed, shift + (std::min)(child.DesiredSize().Height, cross));
            }
            float more = (std::max)(0.0f, needed - (cross - extra));
            if (std::abs(more - extra) > 0.5f) {
                extra = more;
                InvalidateMeasure();
            }
        }
        if (reflow) places.Arranged(reflow, std::move(now));
        return final;
    }
};

/// A new flexible panel; with `fits`, a column as tall as its content.
inline controls::Panel MakeFlex(bool horizontal = false, double spacing = 8, xaml::Thickness padding = {0, 0, 0, 0}, bool fits = false) {
    auto impl = winrt::make_self<FlexPanel>();
    impl->horizontal = horizontal;
    impl->spacing = spacing;
    impl->padding = padding;
    impl->fits = fits;
    controls::Panel panel = impl.as<controls::Panel>();
    SetRole(panel, horizontal ? L"bern-row" : L"bern-column");
    FlexPanel* flex = impl.get();
    KeepReflow(panel, [flex](B::Motion const* motion) { flex->reflow = motion; });
    return panel;
}

/// A flexible spacer inside rows and columns.
inline xaml::UIElement MakeSpacer() {
    controls::Border spacer;
    SetRole(spacer, L"bern-spacer");
    return spacer;
}

// ---------------------------------------------------------------------------
// Parents

/// A collection elements go into: a panel's children, or another list of
/// elements, such as the items of a navigation view.
struct Children {
    std::function<uint32_t()> size;
    std::function<void(uint32_t, xaml::UIElement const&)> insert;
    std::function<std::optional<uint32_t>(xaml::UIElement const&)> find;
    std::function<void(uint32_t)> remove;

    static std::shared_ptr<Children> Of(controls::Panel const& panel) {
        auto made = std::make_shared<Children>();
        auto weak = winrt::make_weak(panel);
        made->size = [weak] { auto p = weak.get(); return p ? p.Children().Size() : 0u; };
        made->insert = [weak](uint32_t at, xaml::UIElement const& element) {
            if (auto p = weak.get()) p.Children().InsertAt((std::min)(at, p.Children().Size()), element);
        };
        made->find = [weak](xaml::UIElement const& element) -> std::optional<uint32_t> {
            uint32_t index;
            if (auto p = weak.get(); p && p.Children().IndexOf(element, index)) return index;
            return std::nullopt;
        };
        made->remove = [weak](uint32_t at) {
            if (auto p = weak.get(); p && at < p.Children().Size()) p.Children().RemoveAt(at);
        };
        return made;
    }

    /// A vector of items, such as `NavigationView.MenuItems`.
    template <class T> static std::shared_ptr<Children> OfVector(winrt::Windows::Foundation::Collections::IVector<T> items) {
        auto made = std::make_shared<Children>();
        made->size = [items] { return items.Size(); };
        made->insert = [items](uint32_t at, xaml::UIElement const& element) { items.InsertAt((std::min)(at, items.Size()), element.as<T>()); };
        made->find = [items](xaml::UIElement const& element) -> std::optional<uint32_t> {
            uint32_t index;
            if (auto item = element.try_as<T>(); item && items.IndexOf(item, index)) return index;
            return std::nullopt;
        };
        made->remove = [items](uint32_t at) { if (at < items.Size()) items.RemoveAt(at); };
        return made;
    }
};

/// What leaving takes for an element with a `disappear` transition: it
/// stays in its place until `leave` calls `done`, then goes.
struct LeaveHook : winrt::implements<LeaveHook, IInspectable> {
    std::function<void(std::function<void()> done)> leave;
};

/// A vertical wheel handler attached by `PointerEvents`, so a horizontal
/// scroll view that intercepts the wheel before its own handler can still
/// forward turns to its own or an enclosing `WheelUp` / `WheelDown`.
struct WheelHook : winrt::implements<WheelHook, IInspectable> {
    std::function<bool(int32_t)> turn;
};

inline winrt::com_ptr<LeaveHook> LeaveHookOf(xaml::UIElement const& element) {
    auto framework = element.try_as<xaml::FrameworkElement>();
    if (!framework) return nullptr;
    auto key = winrt::box_value(L"bern.leave");
    auto resources = framework.Resources();
    if (!resources.HasKey(key)) return nullptr;
    return winrt::get_self<LeaveHook>(resources.Lookup(key))->get_strong();
}

/// Conditional and repeated content gets a region of its own: clearing or
/// reordering a region touches only its elements, and new elements land at
/// the region's place among its siblings. An element playing its
/// `disappear` transition stays in its region, counted, until it is gone.
struct Region {
    struct Entry {
        xaml::UIElement element{nullptr};
        std::shared_ptr<Region> region;
        // The one-shot hook identifies this departure, even if the same
        // native element is mounted again before its animation finishes.
        winrt::com_ptr<LeaveHook> leaving;
    };
    std::vector<Entry> items;
    /// The enclosing region, which outlives this one: the panel keeps the
    /// root, and each region keeps the regions in it.
    Region* up = nullptr;

    void Elements(std::vector<xaml::UIElement>& output, bool withLeaving = true) const {
        for (auto const& item : items) {
            if (item.region) item.region->Elements(output, withLeaving);
            else if (withLeaving || !item.leaving) output.push_back(item.element);
        }
    }
    uint32_t Count() const {
        uint32_t count = 0;
        for (auto const& item : items) count += item.region ? item.region->Count() : 1;
        return count;
    }
    uint32_t Offset() const {
        if (!up) return 0;
        auto before = up->Offset();
        for (auto const& item : up->items) {
            if (item.region) {
                if (item.region.get() == this) break;
                before += item.region->Count();
            } else {
                before += 1;
            }
        }
        return before;
    }
    /// Claim this departure once, even after an enclosing region moved it.
    bool FinishLeave(LeaveHook* hook) {
        for (auto it = items.begin(); it != items.end(); ++it) {
            if (it->region) {
                if (it->region->FinishLeave(hook)) return true;
            } else if (it->leaving.get() == hook) {
                items.erase(it);
                return true;
            }
        }
        return false;
    }
};

/// Keeps a panel's root region alive as long as the panel: regions below
/// it find their place through it long after the builder that made it
/// returned.
struct RegionHolder : winrt::implements<RegionHolder, IInspectable> {
    std::shared_ptr<Region> region = std::make_shared<Region>();
};

/// The root region of `panel`, made on first use.
inline std::shared_ptr<Region> RootRegion(controls::Panel const& panel) {
    auto resources = panel.Resources();
    auto key = winrt::box_value(L"bern.region");
    if (resources.HasKey(key)) return winrt::get_self<RegionHolder>(resources.Lookup(key))->region;
    auto holder = winrt::make_self<RegionHolder>();
    resources.Insert(key, holder.as<IInspectable>());
    return holder->region;
}

/// Stretch `element` and the containers around it that hold something
/// filling, as placing them would have: rows and columns lay out what
/// fills at measure, but their own place in a stack or holder is set when
/// they are placed.
inline void Refill(xaml::FrameworkElement element) {
    for (int depth = 0; element && depth < 32; ++depth) {
        auto parent = element.Parent().try_as<xaml::FrameworkElement>();
        if (!parent) return;
        bool across = FillsRow(element), down = FillsColumn(element);
        auto role = std::wstring(RoleOf(parent));
        // A native view of no size of its own covers the layers it stands in.
        if (!down && RoleOf(Unwrapped(element)) == L"bern-native" && role.starts_with(L"bern-layers")) down = true;
        if (role.starts_with(L"bern-layers")) {
            if (across) element.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
            if (down) element.VerticalAlignment(xaml::VerticalAlignment::Stretch);
            bool rail = Backdrop(element);
            bool w = (across && !rail) || role.ends_with(L"-w") || role.ends_with(L"-wh");
            bool h = (down && !rail) || role.ends_with(L"-h") || role.ends_with(L"-wh");
            if (w || h) {
                SetRole(parent, w && h ? L"bern-layers-wh" : w ? L"bern-layers-w" : L"bern-layers-h");
                if (w) parent.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
                if (h) parent.VerticalAlignment(xaml::VerticalAlignment::Stretch);
            }
        } else if (role == L"bern-frame") {
            if (across) element.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
            if (down) element.VerticalAlignment(xaml::VerticalAlignment::Stretch);
            return;
        } else if (role == L"bern-wrap") {
            if (across) element.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
            if (down) element.VerticalAlignment(xaml::VerticalAlignment::Stretch);
            if (across) parent.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
            if (down) parent.VerticalAlignment(xaml::VerticalAlignment::Stretch);
        } else if (role == L"bern-column") {
            if (across) element.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
        } else if (role == L"bern-row") {
            if (down) element.VerticalAlignment(xaml::VerticalAlignment::Stretch);
        } else if (parent.try_as<controls::ScrollViewer>() || parent.try_as<controls::NavigationView>()) {
            // A scroll view or navigation view owns its own fill role;
            // dynamically mounted content inside it must not overwrite it via
            // `ContentControl` mirroring.
            return;
        } else if (parent.try_as<controls::ContentControl>() || parent.try_as<controls::Border>()) {
            // A holder fills the way what it holds does.
            if (across) element.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
            if (down) element.VerticalAlignment(xaml::VerticalAlignment::Stretch);
            if (!RoleOf(parent).empty() || across || down) Mirror(parent, element);
            if (across) parent.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
            if (down) parent.VerticalAlignment(xaml::VerticalAlignment::Stretch);
        } else {
            return;
        }
        element = parent;
    }
}

struct Parent {
    controls::Panel panel{nullptr};
    std::shared_ptr<Region> region;
    /// Whether children are rows of a form section (cards).
    bool isList = false;
    std::optional<xaml::HorizontalAlignment> crossH;
    std::optional<xaml::VerticalAlignment> crossV;
    /// Where the elements go: the panel's children unless another list.
    std::shared_ptr<Children> list;
    /// The root region of a list that is not a panel's, kept by its
    /// owner.
    std::shared_ptr<Region> root;
    /// Items of a `Flow`: a chip picker's chips are items of it too.
    bool flow = false;
    /// The window's content, directly or through a condition or a
    /// component: a stack there fills the window.
    bool window = false;
    /// Whether rows stretch across the full container width, including controls
    /// that normally keep their own width (such as search result rows).
    bool fillRows = false;

    static Parent Of(controls::Panel const& panel) { return Parent{panel, RootRegion(panel)}; }
    static Parent Window(controls::Panel const& panel) {
        Parent parent = Of(panel);
        parent.window = true;
        return parent;
    }
    static Parent OfList(controls::Panel const& panel) { return Parent{panel, RootRegion(panel), true}; }
    static Parent Aligned(controls::Panel const& panel, std::optional<xaml::HorizontalAlignment> h, std::optional<xaml::VerticalAlignment> v) {
        return Parent{panel, RootRegion(panel), false, h, v};
    }
    /// A parent whose elements go into `items`, such as menu items.
    static Parent Into(std::shared_ptr<Children> items) {
        Parent parent;
        parent.region = std::make_shared<Region>();
        parent.root = parent.region;
        parent.list = std::move(items);
        return parent;
    }

    std::shared_ptr<Children> Items() const { return list ? list : Children::Of(panel); }
    /// The region all this list's regions are in.
    std::shared_ptr<Region> Top() const { return root ? root : RootRegion(panel); }

    bool IsHorizontal() const {
        if (!panel) return false;
        if (auto stack = panel.try_as<controls::StackPanel>()) return stack.Orientation() == controls::Orientation::Horizontal;
        return RoleOf(panel) == L"bern-row";
    }

    /// Add an element at the end of this region.
    void Add(xaml::UIElement const& element) const {
        // What fills stretches across its container; the rest takes the
        // container's alignment.
        bool across = FillsRow(element), down = FillsColumn(element);
        // A native view of no size of its own covers the layers it stands in.
        if (!down && panel && RoleOf(Unwrapped(element)) == L"bern-native" && std::wstring_view(RoleOf(panel)).starts_with(L"bern-layers")) down = true;
        // A stretching container leaves an element that keeps its own size
        // (pictures, stacks) where it is, and a control that keeps its own
        // width (a button) at its leading edge, as on the other targets:
        // the control's style gives it that alignment only once it is on
        // screen. So does a window for its content.
        bool rowDivider = IsHorizontal() && RoleOf(Unwrapped(element)) == L"bern-row-divider";
        if (auto framework = element.try_as<xaml::FrameworkElement>()) {
            bool stretching = crossH ? *crossH == xaml::HorizontalAlignment::Stretch : window;
            bool keepsH = crossH == xaml::HorizontalAlignment::Stretch && framework.HorizontalAlignment() != xaml::HorizontalAlignment::Stretch;
            bool keepsV = crossV == xaml::VerticalAlignment::Stretch && framework.VerticalAlignment() != xaml::VerticalAlignment::Stretch;
            if (stretching && !across && RoleOf(Unwrapped(element)) == L"bern-own-width") framework.HorizontalAlignment(xaml::HorizontalAlignment::Left);
            else if (crossH && (across || !keepsH)) framework.HorizontalAlignment(across ? xaml::HorizontalAlignment::Stretch : *crossH);
            if (rowDivider) framework.VerticalAlignment(xaml::VerticalAlignment::Stretch);
            else if (crossV && (down || !keepsV)) framework.VerticalAlignment(down ? xaml::VerticalAlignment::Stretch : *crossV);
        }
        // A horizontal rail holding something that fills its height fills
        // the height it is given, and a vertical one holding something that
        // fills its width the width.
        if (panel && down && RoleOf(panel) == L"bern-rail-w") {
            SetRole(panel, L"bern-rail-wh");
            panel.VerticalAlignment(xaml::VerticalAlignment::Stretch);
        }
        if (panel && across && RoleOf(panel) == L"bern-rail-h") {
            SetRole(panel, L"bern-rail-wh");
            panel.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
        }
        // Layers holding something that fills fill the same way in turn; a
        // rail takes the size of its layers without making them fill.
        bool rail = Backdrop(element);
        bool downward = down && !rail;
        bool acrossward = across && !rail;
        if (panel && (acrossward || downward)) {
            auto role = std::wstring(RoleOf(panel));
            if (role.starts_with(L"bern-layers")) {
                bool w = acrossward || role.ends_with(L"-w") || role.ends_with(L"-wh");
                bool h = downward || role.ends_with(L"-h") || role.ends_with(L"-wh");
                SetRole(panel, w && h ? L"bern-layers-wh" : w ? L"bern-layers-w" : L"bern-layers-h");
                if (w) panel.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);
                if (h) panel.VerticalAlignment(xaml::VerticalAlignment::Stretch);
            }
        }
        auto index = region->Offset() + region->Count();
        region->items.push_back(Region::Entry{element});
        Items()->insert(index, element);
        // Content that arrives after its containers were placed, such as a
        // branch of a condition, makes them fill in turn.
        if (panel && (across || down)) Refill(panel);
    }

    /// A new empty region at the end of this one.
    Parent Sub() const {
        auto child = std::make_shared<Region>();
        child->up = region.get();
        region->items.push_back(Region::Entry{nullptr, child});
        Parent sub = *this;
        sub.region = child;
        return sub;
    }

    /// Take `element` off its list now.
    void Detach(xaml::UIElement const& element) const {
        auto items = Items();
        if (auto index = items->find(element)) items->remove(*index);
    }

    /// Whether any element inside `entries` carries an active `disappear` leave hook.
    static bool EntriesHaveLeave(std::vector<Region::Entry> const& entries) {
        for (auto const& entry : entries) {
            if (entry.region) {
                if (EntriesHaveLeave(entry.region->items)) return true;
                continue;
            }
            if (entry.leaving) return true;
            if (auto hook = LeaveHookOf(entry.element); hook && hook->leave) return true;
        }
        return false;
    }

    bool HasLeave() const { return region && EntriesHaveLeave(region->items); }

    /// Let the elements of `entries` go: at once, or after their
    /// `disappear` transition, staying counted in `kept` until then. The
    /// transitions start in `leaves`, once the region holds `kept`.
    /// When `detached` is provided, immediately-removed elements are appended
    /// there so the caller can defer their XAML subtree destruction.
    void Let(std::vector<Region::Entry>& entries, std::vector<Region::Entry>& kept, std::vector<std::function<void()>>& leaves,
        std::vector<xaml::UIElement>* detached = nullptr) const {
        for (auto& entry : entries) {
            if (entry.region) {
                Let(entry.region->items, kept, leaves, detached);
                continue;
            }
            if (entry.leaving) {
                kept.push_back(entry);
                continue;
            }
            auto hook = LeaveHookOf(entry.element);
            if (!hook || !hook->leave) {
                if (detached && entry.element) detached->push_back(entry.element);
                Detach(entry.element);
                continue;
            }
            entry.leaving = hook;
            kept.push_back(entry);
            auto element = entry.element;
            auto items = Items();
            std::weak_ptr<Region> weak = Top();
            // Leaving once: the hook goes with the element.
            auto leave = std::move(hook->leave);
            hook->leave = nullptr;
            leaves.push_back([leave, hook, element, items, weak] {
                leave([hook, element, items, weak] {
                    auto region = weak.lock();
                    if (!region || !region->FinishLeave(hook.get())) return;
                    if (auto index = items->find(element)) items->remove(*index);
                });
            });
        }
    }

    /// Remove every element of this region and return those detached immediately
    /// (excluding elements playing a `disappear` leave transition) so callers
    /// can defer destroying heavy detached XAML subtrees across frames.
    std::vector<xaml::UIElement> ClearDetached(bool immediate = false) const {
        std::vector<xaml::UIElement> detached;
        if (immediate) {
            region->Elements(detached);
            region->items.clear();
            for (auto const& element : detached) Detach(element);
            return detached;
        }
        std::vector<Region::Entry> kept;
        std::vector<std::function<void()>> leaves;
        Let(region->items, kept, leaves, &detached);
        region->items = std::move(kept);
        for (auto const& leave : leaves) leave();
        return detached;
    }

    /// Remove every element of this region; elements with a `disappear`
    /// transition stay until it has played.
    void Clear(bool immediate = false) const {
        (void)ClearDetached(immediate);
    }

    /// Put child regions in a new order, keeping their elements; leaving
    /// elements stay after them until they are gone.
    void Reorder(std::vector<Parent> const& order) const {
        std::vector<xaml::UIElement> elements;
        region->Elements(elements);
        auto items = Items();
        for (auto const& element : elements)
            if (auto index = items->find(element)) items->remove(*index);
        std::vector<Region::Entry> leaving;
        for (auto const& item : region->items)
            if (!item.region && item.leaving) leaving.push_back(item);
        region->items.clear();
        for (auto const& child : order) region->items.push_back(Region::Entry{nullptr, child.region});
        for (auto const& item : leaving) region->items.push_back(item);
        auto start = region->Offset();
        elements.clear();
        region->Elements(elements);
        for (uint32_t i = 0; i < elements.size(); ++i) items->insert(start + i, elements[i]);
    }

    /// Drop a child region and its elements; its leaving elements stay in
    /// this region, where the child was, until they are gone.
    void Remove(Parent const& child) const {
        child.Clear();
        auto& entries = region->items;
        for (auto it = entries.begin(); it != entries.end(); ++it) {
            if (it->region.get() != child.region.get()) continue;
            auto leaving = std::move(child.region->items);
            for (auto& entry : leaving) entry.region = nullptr;
            it = entries.erase(it);
            entries.insert(it, leaving.begin(), leaving.end());
            break;
        }
    }
};

// ---------------------------------------------------------------------------
// Controls

/// What a control can do, each the same closure its element runs.
struct Actions {
    std::function<void()> activate;
    std::function<void(std::string const&)> edit;
    std::function<void()> submit;
    std::function<void(bool)> setBool;
    std::function<void(double)> setNumber;
    /// Select an option by its name; false when there is no such option.
    std::function<bool(std::string const&)> select;
    /// Go back; false when there is nothing to go back to.
    std::function<bool()> back;
    std::function<std::optional<std::string>()> value;
    /// Take the keyboard focus, as `ui.focus` does.
    std::function<void()> focus;
    /// Take a file, as if the user chose or dropped it (`ui.set_file`), of
    /// the kinds `files` names.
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
    std::weak_ptr<bool> scopeLive;
    bool hasScopeLive = false;

    bool IsShown() const {
        if (hasScopeLive) {
            auto alive = scopeLive.lock();
            if (!alive || !*alive) return false;
        }
        return IsShownPeeked(shown);
    }
};

/// Mounted controls by target. External entries operate them through the
/// same closures the user's input runs.
namespace Controls {
inline std::map<int64_t, ControlEntry> entries;
inline int64_t next = 1;

inline void Register(Ctx const& ctx, std::string_view id, std::string role, TextFn label, std::function<bool()> enabled, Actions actions) {
    auto token = next++;
    std::weak_ptr<bool> liveToken;
    bool hasLive = false;
    if (Reactive::current) {
        liveToken = Reactive::current->LiveToken();
        hasLive = true;
    }
    entries[token] = ControlEntry{ctx.Target(id), ctx.win, std::move(role), std::move(label), std::move(enabled), std::move(actions), ctx.shown,
        std::move(liveToken), hasLive};
    Reactive::OnCleanup([token] { entries.erase(token); });
}
}

// ---------------------------------------------------------------------------
// Styles and theme resources. WinUI 3 has the Windows 11 resources; the
// system XAML has the Windows 10 ones.

namespace Keys {
inline wchar_t const* SecondaryText = kWinUI ? L"TextFillColorSecondaryBrush" : L"SystemControlForegroundBaseMediumBrush";
inline wchar_t const* Divider = kWinUI ? L"DividerStrokeColorDefaultBrush" : L"SystemControlForegroundBaseLowBrush";
inline wchar_t const* Critical = kWinUI ? L"SystemFillColorCriticalBrush" : L"SystemControlErrorTextForegroundBrush";
inline wchar_t const* VideoBackground = kWinUI ? L"ControlFillColorTertiaryBrush" : L"SystemControlBackgroundBaseLowBrush";
inline wchar_t const* PageBackground = L"ApplicationPageBackgroundThemeBrush";
}

namespace Styles {

inline std::wstring Xaml() {
    std::wstring card = kWinUI
        ? LR"(<Setter Property="Background" Value="{ThemeResource CardBackgroundFillColorDefaultBrush}" />
    <Setter Property="BorderBrush" Value="{ThemeResource CardStrokeColorDefaultBrush}" />
    <Setter Property="BorderThickness" Value="1" />
    <Setter Property="CornerRadius" Value="{ThemeResource ControlCornerRadius}" />)"
        : LR"(<Setter Property="Background" Value="{ThemeResource SystemControlBackgroundListLowBrush}" />)";
    return LR"(<ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
                    xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
  <Style x:Key="BernCard" TargetType="Border">
    )" + card + LR"(
    <Setter Property="Padding" Value="16,12" />
    <Setter Property="MinHeight" Value="56" />
  </Style>
</ResourceDictionary>)";
}

/// An isolated per-theme lightweight brush entry (`Default`/`Dark` vs `Light`),
/// avoiding detached `<StaticResource>` evaluation against the OS theme.
struct ThemedBrushSpec {
    wchar_t const* key;
    char const* role;
    wchar_t const* systemKey;
    winrt::Windows::UI::Color darkFallback;
    winrt::Windows::UI::Color lightFallback;
};

inline void ApplyIsolatedThemeBrushes(xaml::FrameworkElement const& element, std::initializer_list<ThemedBrushSpec> specs);
inline void MakeSubtle(xaml::FrameworkElement const& element);
inline void MakeCritical(controls::Button const& button);

inline void Install(xaml::ResourceDictionary const& resources) {
    try {
        resources.MergedDictionaries().Append(xaml::Markup::XamlReader::Load(Xaml()).as<xaml::ResourceDictionary>());
    } catch (winrt::hresult_error const& error) {
        Report("styles: " + Utf8(error.message()));
    }
}

inline IInspectable Resource(wchar_t const* key) {
    auto resources = xaml::Application::Current().Resources();
    auto boxed = winrt::box_value(key);
    if (resources.HasKey(boxed)) return resources.Lookup(boxed);
    return nullptr;
}

inline xaml::Style Named(wchar_t const* key) {
    if (auto found = Resource(key)) return found.try_as<xaml::Style>();
    return nullptr;
}

inline media::Brush Brush(wchar_t const* key) {
    if (auto found = Resource(key)) return found.try_as<media::Brush>();
    return nullptr;
}

/// How many lightweight dictionaries were parsed and how long that took,
/// for `BERN_FRAME_LOG`.
inline int64_t parsed = 0;
inline double parsing = 0;

/// The dictionary of `xaml`, parsed once and kept for the process: parsing
/// markup is the slow part of building a page, and every element with the
/// same look takes the same dictionary.
inline xaml::ResourceDictionary Dictionary(std::wstring const& xaml) {
    static auto* cache = new std::unordered_map<std::wstring, xaml::ResourceDictionary>();
    if (auto found = cache->find(xaml); found != cache->end()) return found->second;
    auto began = std::chrono::steady_clock::now();
    auto dictionary = xaml::Markup::XamlReader::Load(xaml).as<xaml::ResourceDictionary>();
    ++parsed;
    parsing += std::chrono::duration<double, std::milli>(std::chrono::steady_clock::now() - began).count();
    cache->emplace(xaml, dictionary);
    return dictionary;
}

/// A dictionary of its own with the entries of `shared`, theme dictionaries
/// included: the values are the same objects. A dictionary merged into one
/// element cannot be merged into another, and copying the few entries is
/// far cheaper than parsing the markup again.
inline xaml::ResourceDictionary Copy(xaml::ResourceDictionary const& shared) {
    xaml::ResourceDictionary copy;
    for (auto const& entry : shared) copy.Insert(entry.Key(), entry.Value());
    for (auto const& theme : shared.ThemeDictionaries()) {
        xaml::ResourceDictionary inner;
        for (auto const& entry : theme.Value().as<xaml::ResourceDictionary>()) inner.Insert(entry.Key(), entry.Value());
        copy.ThemeDictionaries().Insert(theme.Key(), inner);
    }
    return copy;
}

inline void Restyle(xaml::FrameworkElement const& element, std::wstring const& xaml) {
    try {
        element.Resources().MergedDictionaries().Append(Copy(Dictionary(xaml)));
    } catch (winrt::hresult_error const& error) {
        Report("styles: " + Utf8(error.message()));
    }
}

/// A style setting properties of `target` elements to theme resources: it
/// follows the element's theme, also when it changes while the
/// application runs. Styles are made once and kept for the process.
inline xaml::Style Themed(wchar_t const* target, std::initializer_list<std::pair<wchar_t const*, wchar_t const*>> setters) {
    static auto* cache = new std::map<std::wstring, xaml::Style>();
    std::wstring id = target;
    std::wstring body;
    for (auto const& [property, key] : setters) {
        id += std::wstring(L"|") + property + L"=" + key;
        body += std::wstring(L"<Setter Property=\"") + property + L"\" Value=\"{ThemeResource " + key + L"}\" />";
    }
    if (auto found = cache->find(id); found != cache->end()) return found->second;
    xaml::Style style{nullptr};
    try {
        style = xaml::Markup::XamlReader::Load(
            LR"(<Style xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" TargetType=")" + std::wstring(target) + L"\">" + body + L"</Style>")
                    .as<xaml::Style>();
    } catch (winrt::hresult_error const& error) {
        Report("styles: " + Utf8(error.message()));
    }
    cache->emplace(id, style);
    return style;
}

/// A text style by Bern's name.
inline xaml::Style TextStyle(char const* style) {
    std::string_view name = style ? style : "";
    wchar_t const* key;
    if (name == "large_title") key = kWinUI ? L"TitleLargeTextBlockStyle" : L"HeaderTextBlockStyle";
    else if (name == "title") key = L"TitleTextBlockStyle";
    else if (name == "title2") key = L"SubtitleTextBlockStyle";
    else if (name == "title3" || name == "headline" || name == "subheadline") key = kWinUI ? L"BodyStrongTextBlockStyle" : L"BaseTextBlockStyle";
    else if (name == "footnote" || name == "caption" || name == "caption2") key = L"CaptionTextBlockStyle";
    else if (name == "strong") key = kWinUI ? L"BodyStrongTextBlockStyle" : L"BaseTextBlockStyle";
    else key = L"BodyTextBlockStyle";
    return Named(key);
}

}

/// Both XAML frontends share the catalog's system glyphs and Fluent paths.
namespace Icons {
inline wchar_t const* Glyph(std::string_view name) { return bern::IconGlyph(name); }

inline controls::FontIcon Font(std::string_view name, double size = 16) {
    controls::FontIcon icon;
    icon.Glyph(Glyph(name));
    icon.FontSize(size);
    return icon;
}

inline media::Geometry PathData(wchar_t const* path, double size = 20) {
    // PathIcon.Data checks for an existing owner. Share only the catalog
    // string: a rebuilt button (or a second icon) needs its own geometry.
    // PathIcon does not stretch its Geometry to Width/Height, so scale the
    // 20-unit Fluent artwork to the requested size on the geometry itself.
    auto geometry = xaml::Markup::XamlBindingHelper::ConvertValue(
        winrt::xaml_typename<media::Geometry>(), winrt::box_value(winrt::hstring{path})).as<media::Geometry>();
    if (size > 0 && std::abs(size - 20.0) > 0.01) {
        media::ScaleTransform scale;
        scale.ScaleX(size / 20.0);
        scale.ScaleY(size / 20.0);
        geometry.Transform(scale);
    }
    return geometry;
}

inline controls::IconElement Icon(std::string_view name, double size = 16) {
    if (auto path = bern::IconPath(name)) {
        controls::PathIcon icon;
        icon.Data(PathData(path, size));
        icon.Width(size);
        icon.Height(size);
        return icon;
    }
    return Font(name, size);
}

#if BERN_WINUI
inline controls::IconSource Source(std::string_view name) {
    // PathIconSource shares its Geometry with IconSourceElement's PathIcon in
    // WinUI 3 and throws E_INVALIDARG (0x80070057) inside InfoBar; callers use
    // `Icon(name, 16)` when `bern::IconPath(name)` is present.
    if (bern::IconPath(name)) return nullptr;
    controls::FontIconSource icon;
    icon.Glyph(Glyph(name));
    return icon;
}
#endif
}

// ---------------------------------------------------------------------------
// Window instances (operations in part 4)

/// A close confirmation waiting for a decision.
struct PendingClose {
    std::string id;
    winrt::hstring message;
    bool canSave = false;
    uint64_t draftRevision = 0;
    bool operator==(PendingClose const&) const = default;
};

/// What the platform shows for a window, in the session catalog's terms.
struct Facts {
    uint8_t visibility = 0, size = 0;
    double x = 0, y = 0, width = 0, height = 0;
    bool focused = false;
    uint32_t actions = 0;
};

namespace B {
struct GlowLight;
inline Cell<winrt::hstring> globalFontFamily{};
inline bool hasGlobalFontFamily = false;
}

struct BoundedScrollOffsets {
    static constexpr size_t kMaxEntries = 256;
    std::list<std::pair<std::string, double>> lru;
    std::unordered_map<std::string, std::list<std::pair<std::string, double>>::iterator> index;

    std::optional<double> Find(std::string const& key) {
        auto found = index.find(key);
        if (found == index.end()) return std::nullopt;
        lru.splice(lru.end(), lru, found->second);
        return found->second->second;
    }

    void Save(std::string const& key, double offset) {
        if (key.empty() || !std::isfinite(offset)) return;
        double clamped = (std::max)(0.0, offset);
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
};

/// One mounted `Modal` or `Alert` content dialog queued on a window's XAML root.
struct ModalEntry {
    winrt::weak_ref<controls::ContentDialog> dialog{nullptr};
    controls::Grid root{nullptr};
    std::function<void()> size;
    std::shared_ptr<bool> closing;
    std::shared_ptr<bool> suspended;
    bool active = false;
    bool removed = false;
};

/// Coordinates `ContentDialog` instances on one XAML root so stacked modals
/// and alerts respect the platform's single-open-dialog limit: mounting a
/// newer dialog suspends and hides the active one without firing its dismiss
/// callback, and restores it automatically once the newer dialog closes.
struct ModalHost {
    std::vector<std::shared_ptr<ModalEntry>> stack;
    std::shared_ptr<ModalEntry> showing;
    /// A window sheet holds this root until its native ShowAsync unwinds.
    std::weak_ptr<Win> presentedSheet;
    bool syncQueued = false;
};

struct Win {
    int kind = 0;
    uint64_t generation = 0;
    std::string id;
    std::string key;
    std::unordered_map<int, std::vector<Cell<Value>>> cells;
    /// Persisted scroll offsets along the scroll axis for `ScrollView(restore_key:)`.
    BoundedScrollOffsets scrollOffsets;
    HWND hwnd = nullptr;
    controls::Grid root{nullptr};
    /// The failure bar: an InfoBar in WinUI 3, a plain bar in the system XAML.
    xaml::FrameworkElement failures{nullptr};
    controls::TextBlock failureText{nullptr};
    Cell<std::optional<PendingClose>> pending;
    // Identity guards against a later draft. The flag stays true until the
    // save completes and turns false while the presenter is restored.
    std::shared_ptr<bool> closeAfterSave;
    // Includes edits and superseding requests during reentrant UI callbacks.
    uint64_t closeRevision = 0;
    bool allowClose = false;
    std::unique_ptr<Scope> scope = std::make_unique<Scope>();
    bool command = false;
    struct PresentationRequest {
        std::function<bool(Facts const&)> satisfied;
        std::function<void(std::optional<Failure> const&)> complete;
        uint64_t id;
    };
    uint64_t nextPresentation = 0;
    std::vector<PresentationRequest> waits;
    controls::ContentDialog dialog{nullptr};
    std::string dialogConfirmation;
    bool reportQueued = false;
    bool movingOrSizing = false;
    bool presenterDirty = true;
    HMONITOR dragMonitor = nullptr;
    UINT dragDpi = 0;
    bool closed = false;
    bool hiddenReusable = false;
    bool hasWindowScopedResource = false;
    Cell<bool> windowShown{true};
    std::shared_ptr<PageSurfaceRegistry> windowSurfaces = std::make_shared<PageSurfaceRegistry>();
    struct SurfaceGroup {
        std::weak_ptr<void> owner;
        std::function<void()> trim;
        std::function<void()> restore;
    };
    std::vector<SurfaceGroup> surfaceGroups;
    uint64_t reusableTrimGen = 0;
    bool focused = false;
    int failuresShown = 0;
    std::optional<std::array<double, 4>> lastFrame;
    /// Expires when the window ends, for work queued on its behalf.
    std::shared_ptr<bool> life = std::make_shared<bool>(true);
#if BERN_WINUI
    xaml::Window window{nullptr};
    controls::TitleBar titleBar{nullptr};
    std::array<double, 3> titleBarInsets{-1, -1, 0};
    controls::IconSource titleIcon{nullptr};
    bool syncingTitleBarActive = false;
    bool titleBarActiveSyncQueued = false;
    winrt::weak_ref<xaml::FrameworkElement> titleBarGuardRoot{nullptr};
    std::vector<std::pair<winrt::weak_ref<xaml::VisualStateGroup>, winrt::event_token>> titleBarGuardTokens;
    HWND cursorShield = nullptr;
    POINT cursorShieldOrigin{};
    enum class FullscreenTransition { None, EnteringFromMaximized, LeavingToMaximized };
    FullscreenTransition fullscreenTransition = FullscreenTransition::None;
    bool fullscreenWasMaximized = false;
    bool hasFullscreenNormalRect = false;
    RECT fullscreenNormalRect{};
    RECT fullscreenMonitorRect{};
    RECT fullscreenWorkRect{};
#else
    xaml::Hosting::DesktopWindowXamlSource source{nullptr};
    HWND island = nullptr;
    /// Where the window was before it filled the screen, and its style.
    WINDOWPLACEMENT restorePlacement{sizeof(WINDOWPLACEMENT)};
    LONG_PTR restoreStyle = 0;
    /// While a page covers a non-unified window, its content reaches the
    /// window's top edge: the system title bar is removed and caption buttons
    /// stand in for it on the page.
    bool bare = false;
    HWND dragBar = nullptr;
    HWND topResizeBar = nullptr;
    HWND leftResizeBar = nullptr;
    HWND rightResizeBar = nullptr;
    bool acrylicActive = false;
    RECT lastDragRect{};
    bool lastDragVisible = false;
    RECT lastTopRect{};
    bool lastTopVisible = false;
    bool dragBarQueued = false;
    bool modalPopupSyncQueued = false;
    controls::StackPanel captionButtons{nullptr};
    controls::Button zoomButton{nullptr};
    /// Unified title bar row (`chrome: unified` on XAML Islands).
    controls::Grid unifiedTitleBar{nullptr};
    controls::StackPanel unifiedLeading{nullptr};
    controls::Image unifiedTitleIcon{nullptr};
    controls::TextBlock unifiedTitleText{nullptr};
    controls::Border unifiedDragSpacer{nullptr};
    controls::ContentPresenter unifiedTrailing{nullptr};
    controls::ColumnDefinition unifiedCaptionCol{nullptr};
#endif

    /// `window.idle`: no input for the window's `idle_after` seconds.
    Cell<bool> fullscreen{false};
    bool changingFullscreen = false;
    // An inactive host may need to be maximized on activation after full screen.
    bool maximizeOnFullscreenRestore = false;
    std::optional<std::pair<double, double>> initialPlacement;
    Cell<bool> touch{winrt::Windows::Devices::Input::TouchCapabilities().TouchPresent() != 0};
    Cell<bool> idle{false};
    /// `window.hovered`: pointer is inside this window (debounced by `hover_leave_delay`).
    Cell<bool> hovered{false};
    uint64_t hoverLeaveGen = 0;
    bool hoverTracking = false;
    UINT_PTR hoverTimerId = 0;
    UINT_PTR hoverPollTimerId = 0;
    /// Borderless background drag and edge resize tracking.
    bool bgDragArmed = false;
    bool bgDragActive = false;
    int bgResizeEdge = 0;
    POINT bgDragOrigin{};
    POINT bgDragWinOrigin{};
    RECT bgResizeStartRect{};
    /// Runtime backdrop mode (`""`/`"default"`, `"solid"`, `"acrylic"`, `"material"`).
    std::string backdropMode;
#if BERN_WINUI
    media::SystemBackdrop backdropHandle{nullptr};
    std::function<void(bool)> setBackdropDark;
    bool backdropDetached = false;
    bool attachedShownOnce = false;
#endif
    bool shownOnce = false;
    bool framePlacementReady = false;
    bool restoreMaximized = false;
    std::optional<RECT> lastNormalOuterRect;
    struct PersistedFrameSnapshot {
        int32_t x = 0;
        int32_t y = 0;
        int32_t width = 0;
        int32_t height = 0;
        bool hasHeight = false;
        bool maximized = false;
        bool operator==(PersistedFrameSnapshot const&) const = default;
    };
    std::optional<PersistedFrameSnapshot> lastSavedFrame;
    bool alwaysOnTopActive = false;
    bool hideOnDeactivateActive = false;
    bool snapToEdgesActive = false;
    bool hiddenByDeactivate = false;
    bool keepScreenOnRequested = false;
    HANDLE displayPowerRequest = nullptr;
    bool displayPowerActive = false;
    /// Locked/dynamic height in DIPs (used for horizontal-only resize and `dynamic_height`).
    double targetHeightDip = 0.0;
    /// Attached floating strip relationship (never counted in `WindowManager::all`).
    Win* attachedHost = nullptr;
    std::vector<std::shared_ptr<Win>> attachedChildren;
    bool attachedShown = false;
    uint64_t attachedAnimGen = 0;
    struct AttachedPlacementCache {
        int x = 0;
        int y = 0;
        int w = 0;
        int h = 0;
        HWND insertAfter = nullptr;
        bool valid = false;
    };
    AttachedPlacementCache attachedPlacement;
#if !BERN_WINUI
    controls::Border attachedBackdrop{nullptr};
    double attachedAnimOffsetDip = 0.0;
#endif
    /// The `idle_area`s of the window, each with its seconds.
    std::vector<std::pair<winrt::weak_ref<xaml::UIElement>, double>> idleAreas;
    /// The lights of the elements with `glow`, and whether the window's
    /// content already follows the pointer for them.
    std::vector<std::shared_ptr<B::GlowLight>> glows;
    bool glowsWatched = false;
    /// Where the mouse is, for `idle_area`s: not known after a touch or a
    /// pen, which do not rest over areas; outside the window; or at
    /// `mousePoint`, in the coordinates of the window's content.
    enum class Mouse { Unknown, Outside, At } mouse = Mouse::Unknown;
    winrt::Windows::Foundation::Point mousePoint{};
    /// Starts the count toward `window.idle` again, with `idle_after`.
    std::function<void()> idleRest;
    /// The keys of the shortcuts with `quiet`, which are no input for
    /// `window.idle`: each says whether it is enabled. `direct` is set for
    /// `KeyDown`-handled hold shortcuts so `TrackIdle` skips them before
    /// `HoldKeys`'s own handler runs.
    struct QuietKey {
        winrt::Windows::System::VirtualKey key;
        winrt::Windows::System::VirtualKeyModifiers modifiers;
        std::function<bool()> enabled;
        bool direct = false;
    };
    std::vector<std::shared_ptr<QuietKey>> quietKeys;
    /// Mounted window/control shortcuts and menu-bar shortcuts dispatched via
    /// tunneling `PreviewKeyDown` ahead of focused buttons/menus.
    struct WindowShortcut {
        uint64_t token = 0;
        winrt::Windows::System::VirtualKey key{};
        winrt::Windows::System::VirtualKeyModifiers modifiers = winrt::Windows::System::VirtualKeyModifiers::None;
        std::function<bool()> invoked;
        bool quiet = false;
    };
    struct HoldShortcut {
        uint64_t token = 0;
        winrt::Windows::System::VirtualKey key{};
        winrt::Windows::System::VirtualKeyModifiers modifiers = winrt::Windows::System::VirtualKeyModifiers::None;
        std::function<bool()> active;
    };
    uint64_t nextShortcutToken = 0;
    bool shortcutPreviewInstalled = false;
    int openSearchPalettes = 0;
    std::vector<std::shared_ptr<WindowShortcut>> shortcuts;
    std::vector<std::shared_ptr<WindowShortcut>> menuBarShortcuts;
    std::vector<std::shared_ptr<HoldShortcut>> holdShortcuts;
    /// Callbacks invoked when the window loses OS activation (`WM_ACTIVATE`),
    /// so held keys cannot stay stuck after Alt+Tab or external focus loss.
    std::vector<std::shared_ptr<std::function<void()>>> onDeactivate;
    /// A `quiet` shortcut's key that `KeyboardAccelerator::Invoked` just
    /// handled before the accompanying `KeyDown` event arrives at `root`.
    std::optional<winrt::Windows::System::VirtualKey> quietKeyConsumed;
    uint64_t quietKeySeq = 0;
    /// The window's layout size by its width: compact, medium, expanded
    /// or large.
    Cell<std::string> size{std::string("expanded")};
    /// The width of the window's content: measured, or before the window
    /// is laid out the width it opens at. Layouts chosen by width go by it
    /// until they measure themselves.
    double width = INFINITY;
    /// `window.short`: shorter than the compact breakpoint.
    Cell<bool> isShort{false};
    /// Whether the window is immersive now: no title bar or toolbar.
    Cell<bool> immersive{false};
    /// Above the content: copies of shared elements while they move.
    controls::Canvas overlay{nullptr};
    /// The window's content host, its page header and the content holder
    /// under the header, which `under_bars` layers reach over.
    controls::Grid host{nullptr};
    xaml::FrameworkElement header{nullptr};
    controls::Grid holder{nullptr};
    /// How many `under_bars` layers are shown: while any is, the content
    /// reaches the window's top edge under the title bar and the header.
    Cell<int> underBars{0};
    /// How many of them are pages over the window, with controls of their
    /// own: while any is, the title bar shows only the caption buttons,
    /// in the appearance of the page shown last ("" for the window's).
    Cell<int> covering{0};
    struct CoveringLayer {
        uint64_t token = 0;
        std::string appearance;
        winrt::weak_ref<xaml::UIElement> root;
    };
    std::vector<CoveringLayer> coverings;
    /// Active window-level `under_bars` / covering layers so `KeepBelowBars`
    /// can locate hosting children in O(1) upward hops instead of walking
    /// entire descendant subtrees.
    std::vector<std::pair<uint64_t, winrt::weak_ref<xaml::UIElement>>> underBarLayers;
#if BERN_WINUI
    /// The regions a window whose bar is hidden last gave the system for
    /// its drag strip: the controls in it, then the strip.
    std::vector<winrt::Windows::Graphics::RectInt32> immersiveDrag;
    bool immersiveDragQueued = false;
#endif
    /// The appearances of non-covering `under_bars` layers that declare one,
    /// the one shown last at the end: a title bar that holds the page header
    /// stands on them. `barLook` counts their changes.
    std::vector<std::pair<uint64_t, std::string>> barAppearances;
    Cell<int> barLook{0};
    std::optional<bool> lastFrameThemeDark;
    std::optional<bool> lastCaptionDark;
    std::optional<bool> lastCaptionThemedBar;
    uint64_t lastCaptionThemeTick = 0;
#if BERN_WINUI
    bool captionInitDone = false;
    std::optional<bool> appliedCaptionDark;
    std::optional<bool> captionTargetDark;
    uint64_t captionStepGen = 0;
    bool captionSyncQueued = false;
    bool captionBarAppearanceDirty = false;
    bool dragRefreshQueued = false;
    std::optional<bool> pendingDragRefresh;
    bool pendingDarkIconsSync = false;
    bool pendingTitleIconFit = false;
    bool pendingTitleBarActive = false;
    bool pendingCaptionHeightFit = false;
    bool pendingTitleBarSurfaceTheme = false;
    bool pendingTitleBarContent = false;
    bool pendingMenuBarVisibility = false;
    bool pendingPlaceHeader = false;
    bool pendingUnifiedCoverSync = false;
    bool pendingCaptionRestore = false;
    double cachedRightInsetDip = 0.0;
    double cachedRightInsetScale = 0.0;
    double cachedRightInsetWidth = 0.0;
    media::SolidColorBrush transparentTitleBarBrush{nullptr};
#endif
    /// Whether a unified window's title bar currently hosts a page header or
    /// merged menu bar and therefore follows the appearance underneath it.
    Cell<bool> unifiedHasHeader{false};
    /// Whether a unified window's title bar currently hosts page header
    /// content or trailing tools and therefore uses WinUI 3's tall (48 DIP)
    /// caption height rather than the compact standard (32 DIP) height.
    Cell<bool> unifiedTall{false};
    /// The page header in the title bar opens with a text, which names the
    /// window in place of the title bar's own icon and title.
    Cell<bool> headerNames{false};
    /// `WindowSet(appearance:)` as last chosen: "light", "dark" or "".
    std::string appearanceMode;
    /// `WindowSet(icon:)` as last chosen, and the loaded non-shared HICONs.
    std::wstring iconFile;
    bool initialChromePending = false;
    bool initialFocusRequested = false;
#if BERN_WINUI && BERN_FIRST_FRAME
    bool initialOpenFailed = false;
    bool initialContentSet = false;
    bool initialRedrawSuspended = false;
    bool initialSplitClaimed = false;
    std::function<void()> attachInitialPanes;
#endif
    void AttachInitialPanes() {
#if BERN_WINUI && BERN_FIRST_FRAME
        if (attachInitialPanes) std::exchange(attachInitialPanes, {})();
#endif
    }
    HICON bigIcon = nullptr, smallIcon = nullptr;
    uint64_t iconGeneration = 0;
    /// Last applied dark-mode state (-1 unset, 0 light, 1 dark) for the
    /// default PE application icon when no `WindowSet(icon:)` override is set.
    int titleIconDark = -1;
    int frameIconDark = -1;
    /// Whether the window's native title bar chrome is currently hidden.
    bool chromeHidden = false;
    /// The window's native `MenuBar` (when declared on `WindowSet`), whether
    /// it sits inside the unified `TitleBar`, the horizontal strip hosting it
    /// in `TitleBar::Content`, and the grid row index where `host` sits (`0`,
    /// `1`, or `2`).
    controls::MenuBar menuBar{nullptr};
    bool unifiedMenuBar = false;
    controls::StackPanel unifiedBarBox{nullptr};
    int32_t hostRow = 0;
    /// Trailing caption-button width in DIPs (`RightInset / scale` on WinUI 3).
    Cell<double> rightInset{0.0};
    /// Native caption-button strip height in DIPs (32 Standard, 48 Tall).
    Cell<double> captionHeight{kTitleBarButtonHeight};
    /// Bumped when top-bar elements (`titleBar`, `unifiedTitleBar`, `menuBar`)
    /// change size or visibility so `KeepBelowBars` refreshes margins.
    Cell<int> barLayoutTick{0};
    /// Whether the window is currently maximized (switches caption shadow mask
    /// between Maximize and Restore).
    Cell<bool> maximized{false};
#if BERN_WINUI
    std::vector<winrt::Windows::Graphics::RectInt32> passthroughRects;
    bool passthroughQueued = false;
    bool coveringCaptionSet = false;
    winrt::Windows::Graphics::RectInt32 coveringCaptionRect{};
    /// Owned windowed-popup HWND that temporarily holds Win32 keyboard focus
    /// for IME text input inside a `ShouldConstrainToRootBounds(false)` popup.
    HWND imePopupHwnd = nullptr;
#endif
    /// A dialog window's content dialog, and the window it shows over.
    controls::ContentDialog sheet{nullptr};
    /// Preserve the mounted content and draft if native presentation fails.
    controls::ContentDialog retrySheet{nullptr};
    bool sheetOpened = false;
    Win* owner = nullptr;
    /// Coordinates stacked `Modal` and `Alert` content dialogs on this window's XAML root.
    std::shared_ptr<ModalHost> modalHost = std::make_shared<ModalHost>();

    WindowDef const& Def() const { return app->windows[kind]; }
    ~Win() {
        if (displayPowerRequest) {
            if (displayPowerActive) {
                PowerClearRequest(displayPowerRequest, PowerRequestDisplayRequired);
                displayPowerActive = false;
            }
            CloseHandle(displayPowerRequest);
            displayPowerRequest = nullptr;
        }
    }
    Cell<Value>& CellOf(Field field);
    bool Write(Field field, Value const& value);
    void Fail(Failure const& failure);
    bool IsBlocked() const { return pending.Peek().has_value(); }
    double Scale() const;
    Facts CurrentFacts();
    void Report();
    void ScheduleReport();
    void Perform(std::function<void()> change, std::function<bool(Facts const&)> satisfied, std::function<void(std::optional<Failure> const&)> complete);
};

inline Value Ctx::Session(int session, int field) const { return win->CellOf(Field{session, field}).Get(); }
inline Value Ctx::WindowFlag(std::string_view name) const {
    if (name == "key") return Value::Text(win ? win->key : std::string());
    if (!win) return Value::Bool(false);
    if (name == "fullscreen") return Value::Bool(win->fullscreen.Get());
    if (name == "touch") return Value::Bool(win->touch.Get());
    if (name == "idle") return Value::Bool(win->idle.Get());
    if (name == "hovered") return Value::Bool(win->attachedHost ? win->attachedHost->hovered.Get() : win->hovered.Get());
    if (name == "short") return Value::Bool(win->isShort.Get());
    // A Windows desktop app never runs on a television.
    if (name == "tv") return Value::Bool(false);
    // Windows desktops do not report Android's low-RAM flag.
    if (name == "low_ram") return Value::Bool(false);
    // A Windows PC has a keyboard and a native window menu bar.
    if (name == "keyboard" || name == "menu_bar") return Value::Bool(true);
    return Value::Bool(win->size.Get() == name);
}
inline Value Ctx::Player(std::string_view player, std::string_view field) const {
    // Before the hub reports the player: nothing playing, the hub's
    // default volume.
    auto state = Media::State(std::string(player)).value_or(PlayerState{});
    double position = static_cast<double>(state.positionMs) / 1000;
    double duration = state.durationMs ? static_cast<double>(*state.durationMs) / 1000 : 0.0;
    if (field == "position") return Value::Float(position);
    if (field == "duration") return Value::Float(duration);
    if (field == "progress") return Value::Float(duration > 0 ? (std::clamp)(position / duration, 0.0, 1.0) : 0.0);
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
inline double B::Len::Now(Ctx const& ctx) const {
    if (fixed) return *fixed;
    return bound ? R::AsDouble(bound(ctx)) : 0.0;
}
inline Value Ctx::Read(Field field) const { return win->CellOf(field).Get(); }
inline Value Ctx::Peek(Field field) const { return win->CellOf(field).Peek(); }
inline bool Ctx::Write(Field field, Value const& value) const { return win->Write(field, value); }

/// A failed command shows in the context's window.
inline std::function<void(Failure const&)> ShowIn(Ctx const& ctx) {
    auto win = ctx.win;
    // The reply may come after the window ended.
    std::weak_ptr<bool> alive = win ? std::weak_ptr<bool>(win->life) : std::weak_ptr<bool>();
    return [win, alive, generation = win ? win->generation : 0](Failure const& failure) {
        if (!alive.expired() && !win->closed && !win->hiddenReusable && win->generation == generation)
            win->Fail(failure);
    };
}

/// `Host::Dispatch` with the failure shown in the context's window.
inline void Dispatch(Ctx const& ctx, int command, Values const& args, Done done = nullptr) {
    Host::Dispatch(command, args, std::move(done), ShowIn(ctx));
}

namespace WindowOps {
void ToggleFullscreen(Ctx const& ctx, std::string const& kind, std::string const& key = {});
void Open(Ctx const& ctx, std::string const& kind, std::string const& key = {});
void Activate(Ctx const& ctx, std::string const& kind, std::string const& key = {});
void Close(Ctx const& ctx, std::string const& kind, std::string const& key = {});
}

namespace MediaOps {
inline void Send(Ctx const& ctx, MediaOp op, std::string const& player, Values const& args = {}) {
    Media::Send(op, player, args, ShowIn(ctx));
}
/// `players.<id>.open(source)`: `source` is a `MediaSource` value.
inline void Open(Ctx const& ctx, std::string const& player, Value const& source) { Send(ctx, MediaOp::Open, player, {source}); }
}

namespace Snapshot {
void Schedule();
}

/// VSync-paced next-frame queue backed by `CompositionTarget::Rendering` with
/// a timer fallback when rendering is paused (display off / minimized). Keeps
/// incremental virtualization, teardown, and runtime chrome sync work strictly
/// bounded per compositor frame instead of starving rendering via `Host::Post`.
namespace FrameQueue {
struct State {
    std::vector<std::function<void()>> pending;
    bool scheduled = false;
    winrt::event_token renderToken{};
    uint64_t generation = 0;
};

inline State& Shared() {
    static auto* state = new State();
    return *state;
}

inline void Flush() {
    auto& st = Shared();
    if (!st.scheduled) return;
    st.scheduled = false;
    ++st.generation;
    if (st.renderToken.value != 0) {
        media::CompositionTarget::Rendering(st.renderToken);
        st.renderToken = {};
    }
    auto batch = std::move(st.pending);
    st.pending.clear();
    for (auto& fn : batch) {
        if (!fn) continue;
        try {
            fn();
        } catch (...) {
            ReportCurrent("frame");
        }
    }
}

inline void Schedule(std::function<void()> fn) {
    auto& st = Shared();
    st.pending.push_back(std::move(fn));
    if (st.scheduled) return;
    st.scheduled = true;
    uint64_t mine = ++st.generation;
    st.renderToken = media::CompositionTarget::Rendering([](auto&&, auto&&) {
        Flush();
    });
    Host::After(std::chrono::milliseconds(16), [mine] {
        auto& cur = Shared();
        if (cur.scheduled && cur.generation == mine) Flush();
    });
}
}  // namespace FrameQueue

/// Frame-budgeted deferred teardown queue for detached virtualized rows,
/// evicted kept-alive pages, and closed conditional branches (`Slot` / `When`).
/// Removes visual hosts immediately on the UI thread, then slices reactive
/// scope cleanups and detached XAML subtrees across subsequent compositor
/// frames within a `<= 1.2 ms` per-frame budget.
namespace DeferredDispose {
inline constexpr double kBudgetMs = 1.2;
inline constexpr size_t kCleanupBatch = 16;

struct Entry {
    std::unique_ptr<Scope> scope;
    controls::Panel host{nullptr};
    std::vector<xaml::UIElement> detached;
};

struct Queue {
    std::deque<Entry> entries;
    bool scheduled = false;
    bool draining = false;
    uint64_t compactGen = 0;
    std::vector<std::function<void()>> idleTrimHooks;
};

inline Queue& State() {
    static auto* queue = new Queue();
    return *queue;
}

inline bool IsDraining() {
    return State().draining;
}

inline void TrimDxgiDevice(ID3D11Device* device) {
    if (!device) return;
    winrt::com_ptr<IDXGIDevice3> dxgi3;
    if (SUCCEEDED(device->QueryInterface(__uuidof(IDXGIDevice3), dxgi3.put_void())) && dxgi3) {
        dxgi3->Trim();
    }
}

inline void RegisterIdleTrimHook(std::function<void()> hook) {
    if (!hook) return;
    State().idleTrimHooks.push_back(std::move(hook));
}

inline std::atomic<bool>& HeapTrimQueued() {
    static std::atomic<bool> queued{false};
    return queued;
}

inline VOID CALLBACK BackgroundHeapTrimCallback(PTP_CALLBACK_INSTANCE, PVOID) {
    struct Guard {
        ~Guard() { HeapTrimQueued().store(false, std::memory_order_release); }
    } reset;
    if (HANDLE heap = GetProcessHeap()) HeapCompact(heap, 0);
    _heapmin();
}

inline void QueueBackgroundHeapTrim() {
    if (HeapTrimQueued().exchange(true, std::memory_order_acq_rel)) return;
    if (!TrySubmitThreadpoolCallback(BackgroundHeapTrimCallback, nullptr, nullptr)) {
        HeapTrimQueued().store(false, std::memory_order_release);
    }
}

inline void RunIdleMemoryTrim() {
    bern::pictures::TrimMemoryCache();
    auto hooks = State().idleTrimHooks;
    for (auto const& hook : hooks) {
        if (hook) hook();
    }
    QueueBackgroundHeapTrim();
}

inline void ScheduleIdleHeapCompact(Queue& q) {
    uint64_t gen = ++q.compactGen;
    Host::After(std::chrono::milliseconds(250), [gen] {
        auto& st = State();
        if (st.compactGen != gen || !st.entries.empty() || st.draining) return;
        RunIdleMemoryTrim();
    });
}

inline void RequestIdleTrim() {
    auto& q = State();
    if (!q.entries.empty() || q.draining) return;
    ScheduleIdleHeapCompact(q);
}

inline void Drain();

/// Schedule the next teardown slice strictly outside `CompositionTarget::Rendering`
/// via `Host::Post` (normal-priority message pump), optionally waiting for the
/// next compositor frame tick first so current-frame rendering is never stalled.
inline void ScheduleDrain(Queue& q, bool nextFrame = true) {
    if (q.scheduled) return;
    q.scheduled = true;
    if (nextFrame) {
        FrameQueue::Schedule([] {
            Host::Post([] { Drain(); });
        });
    } else {
        Host::Post([] { Drain(); });
    }
}

inline void Drain() {
    auto& q = State();
    q.scheduled = false;
    if (q.draining) return;
    q.draining = true;
    struct Guard {
        Queue& queue;
        ~Guard() { queue.draining = false; }
    } guard{q};
    double startMs = bern::QpcMillis();
    size_t workUnits = 0;
    while (!q.entries.empty()) {
        if (workUnits > 0 && (bern::QpcMillis() - startMs) >= kBudgetMs) {
            ScheduleDrain(q, true);
            return;
        }
        auto& entry = q.entries.front();
        if (entry.scope) {
            if (entry.scope->disposed) {
                entry.scope.reset();
                continue;
            }
            Scope* frontPtr = entry.scope.get();
            bool done = entry.scope->DisposeSome(kCleanupBatch);
            ++workUnits;
            if (q.entries.empty() || q.entries.front().scope.get() != frontPtr) continue;
            if (!done) continue;
            q.entries.front().scope.reset();
            continue;
        }
        if (entry.host) {
            try {
                auto children = entry.host.Children();
                if (children.Size() > 0) {
                    children.RemoveAtEnd();
                    ++workUnits;
                    continue;
                }
            } catch (...) {
                ReportCurrent("dispose");
            }
            entry.host = nullptr;
            ++workUnits;
            continue;
        }
        if (!entry.detached.empty()) {
            try {
                entry.detached.pop_back();
            } catch (...) {
                ReportCurrent("dispose");
            }
            ++workUnits;
            continue;
        }
        q.entries.pop_front();
    }
    if (workUnits > 0 && q.entries.empty()) {
        ScheduleIdleHeapCompact(q);
    }
}

inline void Enqueue(std::unique_ptr<Scope> scope, controls::Panel host = nullptr, std::vector<xaml::UIElement> detached = {}) {
    if ((!scope || scope->disposed) && !host && detached.empty()) return;
    auto& q = State();
    ++q.compactGen;
    q.entries.push_back(Entry{std::move(scope), std::move(host), std::move(detached)});
    if (!q.scheduled && !q.draining) {
        ScheduleDrain(q, true);
    }
}

/// Insert a nested scope ahead of its currently-draining parent entry so child
/// `OnCleanup` callbacks always complete before the parent releases its detached
/// XAML subtree.
inline void EnqueueFront(std::unique_ptr<Scope> scope, controls::Panel host = nullptr, std::vector<xaml::UIElement> detached = {}) {
    if ((!scope || scope->disposed) && !host && detached.empty()) return;
    auto& q = State();
    ++q.compactGen;
    q.entries.push_front(Entry{std::move(scope), std::move(host), std::move(detached)});
    if (!q.scheduled && !q.draining) {
        ScheduleDrain(q, true);
    }
}

/// Synchronously drain all queued disposals (used during window teardown before
/// closing XAML Islands or releasing `Win`).
inline void FlushAll() {
    auto& q = State();
    q.scheduled = false;
    ++q.compactGen;
    while (!q.entries.empty()) {
        auto entry = std::move(q.entries.front());
        q.entries.pop_front();
        if (entry.scope) entry.scope->Dispose();
        if (entry.host) {
            entry.host.Children().Clear();
            entry.host = nullptr;
        }
        entry.detached.clear();
    }
}
}  // namespace DeferredDispose

inline double CaptionHeight(Win* win) {
    if (win) {
        double h = win->captionHeight.Get();
        if (h > 0) return h;
    }
    return kTitleBarButtonHeight;
}

namespace B {
inline controls::Grid Header(std::shared_ptr<Page> page, TextFn fallback, bool showTitle);
}

namespace WindowManager {
inline void WireDragArea(Win* win, xaml::UIElement const& surface);
inline void BeginPointerWindowDrag(Win& w);
inline void EndPointerWindowDrag(Win& w, xaml::UIElement const& surface);
inline bool IsPointerDragStillPressed(xaml::Input::PointerRoutedEventArgs const& args);
inline void SnapFloatingWindowPos(Win const& win, int& x, int& y, int w, int h);
inline void RepositionAttached(Win& host, bool forceZOrder = false);
#if BERN_WINUI
inline bool IsPointInCaptionButtons(Win const& win, winrt::Windows::Foundation::Point const& pt);
inline void QueueTitleBarPassthrough(Win* win);
#else
inline void QueueDragBarSync(Win* win);
inline void QueueModalPopupBoundsSync(Win* win);
#endif
}
