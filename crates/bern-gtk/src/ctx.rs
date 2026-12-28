//! What a component body reads: its window, the window's drafts, the
//! component name for control targets, the row key inside lists, local
//! variables, and the page whose header shows titles, back and tools.

use crate::protocol::Value;
use crate::reactive::{Version, on_cleanup};
use crate::windows::Win;
use crate::{Get, host};
use gtk::prelude::*;
use std::cell::{Cell as StdCell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::hash::Hash;
use std::rc::Rc;

/// Upper bound for runtime caches (scroll offsets, canvas picture averages).
pub(crate) const BOUNDED_CACHE_CAP: usize = 256;

/// Bounded LRU cache backed by a `HashMap` and an access-order deque.
pub(crate) struct BoundedLru<K, V> {
    cap: usize,
    map: HashMap<K, (V, u64)>,
    order: VecDeque<(K, u64)>,
    clock: u64,
}

impl<K: Eq + Hash + Clone, V> BoundedLru<K, V> {
    pub(crate) fn new(cap: usize) -> Self {
        Self {
            cap: cap.max(1),
            map: HashMap::new(),
            order: VecDeque::new(),
            clock: 0,
        }
    }

    pub(crate) fn get(&mut self, key: &K) -> Option<&V> {
        let entry = self.map.get_mut(key)?;
        self.clock = self.clock.wrapping_add(1);
        entry.1 = self.clock;
        self.order.push_back((key.clone(), self.clock));
        self.compact_order();
        self.map.get(key).map(|(value, _)| value)
    }

    pub(crate) fn insert(&mut self, key: K, value: V) {
        self.clock = self.clock.wrapping_add(1);
        let stamp = self.clock;
        self.map.insert(key.clone(), (value, stamp));
        self.order.push_back((key, stamp));
        while self.map.len() > self.cap {
            let Some((old_key, old_stamp)) = self.order.pop_front() else {
                break;
            };
            if self
                .map
                .get(&old_key)
                .is_some_and(|(_, current_stamp)| *current_stamp == old_stamp)
            {
                self.map.remove(&old_key);
            }
        }
        self.compact_order();
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.map.len()
    }

    fn compact_order(&mut self) {
        let threshold = self.cap.max(32) * 2;
        if self.order.len() <= threshold {
            return;
        }
        let map = &self.map;
        self.order
            .retain(|(k, stamp)| map.get(k).is_some_and(|(_, s)| s == stamp));
    }
}

type TrimHandlerEntry = (u64, Rc<dyn Fn(bool)>);
type ShownGuard = Vec<crate::reactive::Cell<bool>>;
type PageEntry<T> = (u64, ShownGuard, T);

/// Lifecycle scope of a kept-alive page (`Tabs` / `KeepAliveMatch`) or a
/// hot-reusable auxiliary window. Coordinates instant hiding isolation (`shown`)
/// and delayed surface/list trimming & frame-sliced restore (`on_trim`).
pub(crate) struct PageScope {
    pub(crate) shown: crate::reactive::Cell<bool>,
    trim_handlers: RefCell<Vec<TrimHandlerEntry>>,
    next_token: StdCell<u64>,
    trimmed: StdCell<bool>,
}

impl PageScope {
    pub(crate) fn new(initial_shown: bool) -> Rc<Self> {
        Rc::new(Self {
            shown: crate::reactive::Cell::new(initial_shown),
            trim_handlers: RefCell::new(Vec::new()),
            next_token: StdCell::new(1),
            trimmed: StdCell::new(false),
        })
    }

    pub(crate) fn set_shown(&self, shown: bool) {
        self.shown.set(shown);
    }

    pub(crate) fn on_trim(self: &Rc<Self>, handler: impl Fn(bool) + 'static) {
        let token = self.next_token.get();
        self.next_token.set(token + 1);
        let handler: Rc<dyn Fn(bool)> = Rc::new(handler);
        self.trim_handlers
            .borrow_mut()
            .push((token, Rc::clone(&handler)));
        if self.trimmed.get() {
            handler(true);
        }
        let weak = Rc::downgrade(self);
        on_cleanup(move || {
            if let Some(scope) = weak.upgrade() {
                scope
                    .trim_handlers
                    .borrow_mut()
                    .retain(|(id, _)| *id != token);
            }
        });
    }

    pub(crate) fn trim(&self) {
        if self.trimmed.replace(true) {
            return;
        }
        let handlers: Vec<Rc<dyn Fn(bool)>> = self
            .trim_handlers
            .borrow()
            .iter()
            .map(|(_, h)| Rc::clone(h))
            .collect();
        for handler in handlers {
            handler(true);
        }
    }

    pub(crate) fn restore(&self) {
        if !self.trimmed.replace(false) {
            return;
        }
        let handlers: Vec<Rc<dyn Fn(bool)>> = self
            .trim_handlers
            .borrow()
            .iter()
            .map(|(_, h)| Rc::clone(h))
            .collect();
        for handler in handlers {
            handler(false);
        }
    }
}

thread_local! {
    static FALLBACK_SCROLL_OFFSETS: RefCell<BoundedLru<String, f64>> =
        RefCell::new(BoundedLru::new(BOUNDED_CACHE_CAP));
}

/// A writable session field bound to a control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field {
    /// Global index of the session type.
    pub session: usize,
    pub field: usize,
}

struct Local {
    name: &'static str,
    get: Rc<dyn Fn() -> Value>,
    next: Option<Rc<Local>>,
}

struct Inner {
    /// None in the menu of the status item, which belongs to no window.
    win: Option<Rc<Win>>,
    comp: &'static str,
    /// The key of every repeated row the content is in, outermost first.
    keys: Vec<Rc<dyn Fn() -> String>>,
    locals: Option<Rc<Local>>,
    page: Option<Rc<Page>>,
    toolbar: bool,
    /// The route path of the enclosing navigation.
    nav: Option<Field>,
    /// Whether this content is showing, for its page tools, shortcuts, timers,
    /// controls, and kept-alive page isolation (outermost to innermost).
    shown: Vec<crate::reactive::Cell<bool>>,
    /// The innermost kept-alive page / warm window scope, for hidden surface trim.
    page_scope: Option<Rc<PageScope>>,
    /// The scroll view the content is in.
    scroll: Option<Rc<crate::features::ScrollScope>>,
    /// The sidebar whose items the content lists.
    sidebar: Option<Rc<crate::structure::Registry>>,
    /// The tab view whose tabs the content declares.
    tabs: Option<Rc<crate::structure::TabRegistry>>,
    /// The row layout of the form the content is in.
    form: Option<Rc<crate::widgets::RowLayout>>,
    /// The search palette whose results the content lists.
    palette: Option<Rc<crate::palette::Palette>>,
    /// In a modal as tall as its content: a scroll view says the height
    /// of what it scrolls.
    fits: bool,
    /// Whether an enclosing `Tooltip` owns the hover tip for controls here.
    in_tooltip: bool,
    /// Local appearance (`"dark"` or `"light"`) from an enclosing `appearance:`,
    /// forwarded to popovers declared inside `Toolbar`s outside the widget tree.
    appearance: Option<&'static str>,
}

/// The context generated code evaluates expressions in.
#[derive(Clone)]
pub struct Ctx(Rc<Inner>);

impl Ctx {
    /// The context of a window's own content: controls written in the
    /// window itself are named after it.
    pub(crate) fn root(win: Rc<Win>, page: Option<Rc<Page>>) -> Self {
        let mut shown = Vec::new();
        let page_scope = win.page_scope.clone();
        if let Some(scope) = &page_scope {
            shown.push(scope.shown.clone());
        }
        Self(Rc::new(Inner {
            comp: win.kind_id(),
            win: Some(win),
            keys: Vec::new(),
            locals: None,
            page,
            toolbar: false,
            nav: None,
            shown,
            page_scope,
            scroll: None,
            sidebar: None,
            tabs: None,
            form: None,
            palette: None,
            fits: false,
            in_tooltip: false,
            appearance: None,
        }))
    }

    /// The context of an attached window embedded in its host window: control
    /// targets are named after the attached window, while `window.*` (including
    /// `window.hovered`) reads the host window's reactive state.
    pub(crate) fn for_attached(win: Rc<Win>, comp: &'static str) -> Self {
        Self(Rc::new(Inner {
            comp,
            win: Some(win),
            keys: Vec::new(),
            locals: None,
            page: None,
            toolbar: false,
            nav: None,
            shown: Vec::new(),
            page_scope: None,
            scroll: None,
            sidebar: None,
            tabs: None,
            form: None,
            palette: None,
            fits: false,
            in_tooltip: false,
            appearance: None,
        }))
    }

    fn with(&self, change: impl FnOnce(&mut Inner)) -> Self {
        let mut inner = Inner {
            win: self.0.win.clone(),
            comp: self.0.comp,
            keys: self.0.keys.clone(),
            locals: self.0.locals.clone(),
            page: self.0.page.clone(),
            toolbar: self.0.toolbar,
            nav: self.0.nav,
            shown: self.0.shown.clone(),
            page_scope: self.0.page_scope.clone(),
            scroll: self.0.scroll.clone(),
            sidebar: self.0.sidebar.clone(),
            tabs: self.0.tabs.clone(),
            form: self.0.form.clone(),
            palette: self.0.palette.clone(),
            fits: self.0.fits,
            in_tooltip: self.0.in_tooltip,
            appearance: self.0.appearance,
        };
        change(&mut inner);
        Self(Rc::new(inner))
    }

    /// The context of the status item's menu: it reads engine state and
    /// runs commands, and failures show in the primary window while it is
    /// open.
    pub(crate) fn detached(comp: &'static str, win: Option<Rc<Win>>) -> Self {
        Self(Rc::new(Inner {
            comp,
            win,
            keys: Vec::new(),
            locals: None,
            page: None,
            toolbar: false,
            nav: None,
            shown: Vec::new(),
            page_scope: None,
            scroll: None,
            sidebar: None,
            tabs: None,
            form: None,
            palette: None,
            fits: false,
            in_tooltip: false,
            appearance: None,
        }))
    }

    /// The window the content is in; content is always in one, only the
    /// status item's menu is not, and it builds no content.
    pub(crate) fn win(&self) -> &Rc<Win> {
        self.0.win.as_ref().expect("content belongs to a window")
    }

    /// The window to show a failure in, if any.
    pub(crate) fn window_of(&self) -> Option<&Rc<Win>> {
        self.0.win.as_ref()
    }

    pub(crate) fn page(&self) -> Option<&Rc<Page>> {
        self.0.page.as_ref()
    }

    pub(crate) fn in_toolbar(&self) -> bool {
        self.0.toolbar
    }

    pub(crate) fn appearance(&self) -> Option<&'static str> {
        self.0.appearance
    }

    pub(crate) fn with_appearance(&self, appearance: &'static str) -> Self {
        self.with(|inner| inner.appearance = Some(appearance))
    }

    /// Engine state field, recording a dependency.
    pub fn engine(&self, field: usize) -> Value {
        host::engine_value(field)
    }

    /// A field of the window's session drafts, recording a dependency.
    pub fn session(&self, session: usize, field: usize) -> Value {
        self.win().cell(Field { session, field }).get()
    }

    /// UI state of the window, such as `window.idle` and `window.compact`,
    /// recording a dependency.
    pub fn window(&self, field: &str) -> Value {
        self.win().state(field)
    }

    /// A local variable: a component parameter, row variable or pattern
    /// binding.
    pub fn local(&self, name: &str) -> Value {
        let mut local = self.0.locals.as_deref();
        while let Some(current) = local {
            if current.name == name {
                return (current.get)();
            }
            local = current.next.as_deref();
        }
        Value::Unit
    }

    /// The context of a referenced component: its own name and parameters,
    /// evaluated in this context.
    pub fn child(&self, comp: &'static str, params: Vec<(&'static str, Get)>) -> Self {
        let parent = self.clone();
        let mut locals = None;
        for (name, get) in params {
            let at = parent.clone();
            locals = Some(Rc::new(Local {
                name,
                get: Rc::new(move || get(&at)),
                next: locals,
            }));
        }
        // Row keys stay: a control in a component in a row is that row's.
        self.with(|inner| {
            inner.comp = comp;
            inner.locals = locals;
        })
    }

    /// The context with a local variable: a row variable or pattern
    /// binding, which the menu of the status item binds itself.
    pub fn with_local(&self, name: &'static str, get: Rc<dyn Fn() -> Value>) -> Self {
        let next = self.0.locals.clone();
        self.with(|inner| {
            inner.locals = Some(Rc::new(Local { name, get, next }));
        })
    }

    pub(crate) fn with_key(&self, key: Rc<dyn Fn() -> String>) -> Self {
        self.with(|inner| inner.keys.push(key))
    }

    pub(crate) fn with_scroll(&self, scroll: Rc<crate::features::ScrollScope>) -> Self {
        self.with(|inner| inner.scroll = Some(scroll))
    }

    pub(crate) fn scroll(&self) -> Option<&Rc<crate::features::ScrollScope>> {
        self.0.scroll.as_ref()
    }

    pub(crate) fn scroll_offset(&self, key: &str) -> Option<f64> {
        let key_string = key.to_string();
        if let Some(win) = &self.0.win {
            win.scroll_offsets.borrow_mut().get(&key_string).copied()
        } else {
            FALLBACK_SCROLL_OFFSETS.with(|map| map.borrow_mut().get(&key_string).copied())
        }
    }

    pub(crate) fn set_scroll_offset(&self, key: String, offset: f64) {
        if key.is_empty() || !offset.is_finite() {
            return;
        }
        let clamped = offset.max(0.0);
        if let Some(win) = &self.0.win {
            win.scroll_offsets.borrow_mut().insert(key, clamped);
        } else {
            FALLBACK_SCROLL_OFFSETS.with(|map| {
                map.borrow_mut().insert(key, clamped);
            });
        }
    }

    /// The content of a modal as tall as its content.
    pub(crate) fn fitting(&self) -> Self {
        self.with(|inner| inner.fits = true)
    }

    pub(crate) fn fits(&self) -> bool {
        self.0.fits
    }

    pub(crate) fn with_sidebar(&self, sidebar: Rc<crate::structure::Registry>) -> Self {
        self.with(|inner| inner.sidebar = Some(sidebar))
    }

    pub(crate) fn sidebar(&self) -> Option<&Rc<crate::structure::Registry>> {
        self.0.sidebar.as_ref()
    }

    pub(crate) fn with_tabs(&self, tabs: Rc<crate::structure::TabRegistry>) -> Self {
        self.with(|inner| inner.tabs = Some(tabs))
    }

    pub(crate) fn tabs(&self) -> Option<&Rc<crate::structure::TabRegistry>> {
        self.0.tabs.as_ref()
    }

    pub(crate) fn with_form(&self, form: Rc<crate::widgets::RowLayout>) -> Self {
        self.with(|inner| inner.form = Some(form))
    }

    pub(crate) fn form(&self) -> Option<&Rc<crate::widgets::RowLayout>> {
        self.0.form.as_ref()
    }

    pub(crate) fn with_palette(&self, palette: Rc<crate::palette::Palette>) -> Self {
        self.with(|inner| inner.palette = Some(palette))
    }

    pub(crate) fn palette(&self) -> Option<&Rc<crate::palette::Palette>> {
        self.0.palette.as_ref()
    }

    pub(crate) fn with_page(&self, page: Rc<Page>) -> Self {
        self.with(|inner| inner.page = Some(page))
    }

    pub(crate) fn with_nav(&self, path: Field) -> Self {
        self.with(|inner| inner.nav = Some(path))
    }

    pub(crate) fn with_shown(&self, shown: crate::reactive::Cell<bool>) -> Self {
        self.with(|inner| inner.shown.push(shown))
    }

    pub(crate) fn with_page_scope(&self, scope: Rc<PageScope>) -> Self {
        self.with(|inner| {
            inner.shown.push(scope.shown.clone());
            inner.page_scope = Some(scope);
        })
    }

    pub(crate) fn page_scope(&self) -> Option<&Rc<PageScope>> {
        self.0.page_scope.as_ref()
    }

    pub(crate) fn shown_cells(&self) -> Vec<crate::reactive::Cell<bool>> {
        self.0.shown.clone()
    }

    /// Whether this content is showing; content under a pushed destination or
    /// inside a hidden kept-alive page is not. Records reactive dependencies.
    pub(crate) fn shown(&self) -> bool {
        let mut visible = true;
        for cell in &self.0.shown {
            if !cell.get() {
                visible = false;
            }
        }
        visible
    }

    /// Non-tracking visibility check for shortcuts and control queries.
    pub(crate) fn shown_peek(&self) -> bool {
        self.0.shown.iter().all(|cell| cell.peek())
    }

    pub(crate) fn nav(&self) -> Option<Field> {
        self.0.nav
    }

    pub(crate) fn toolbar(&self) -> Self {
        self.with(|inner| inner.toolbar = true)
    }

    /// The context of content outside the toolbar, such as search results.
    pub(crate) fn outside_toolbar(&self) -> Self {
        self.with(|inner| inner.toolbar = false)
    }

    pub(crate) fn in_tooltip(&self) -> bool {
        self.0.in_tooltip
    }

    pub(crate) fn with_tooltip(&self) -> Self {
        self.with(|inner| inner.in_tooltip = true)
    }

    pub(crate) fn without_tooltip(&self) -> Self {
        self.with(|inner| inner.in_tooltip = false)
    }

    /// The control target of `id` in this context: `component.id`, with the
    /// row key inside lists.
    pub(crate) fn target(&self, id: &str) -> String {
        let mut target = format!("{}.{id}", self.0.comp);
        for key in &self.0.keys {
            target.push_str(&format!("[{}]", key()));
        }
        target
    }

    /// Write a session field of this window: the session runtime first,
    /// then the cell. Returns false when the runtime refused the write.
    pub(crate) fn write(&self, field: Field, value: Value) -> bool {
        self.win().write(field, value)
    }

    pub(crate) fn read(&self, field: Field) -> Value {
        self.win().cell(field).get()
    }

    pub(crate) fn peek(&self, field: Field) -> Value {
        self.win().cell(field).peek()
    }
}

fn all_shown(cells: &[crate::reactive::Cell<bool>]) -> bool {
    let mut visible = true;
    for cell in cells {
        if !cell.get() {
            visible = false;
        }
    }
    visible
}

/// A page with a header: titles, back actions, title widgets and tools
/// registered by what it shows. The innermost active registration wins.
pub struct Page {
    titles: RefCell<Vec<PageEntry<crate::TextFn>>>,
    backs: RefCell<Vec<PageEntry<crate::Thunk>>>,
    title_widgets: RefCell<Vec<PageEntry<gtk::Widget>>>,
    hidden: RefCell<Vec<(u64, ShownGuard)>>,
    accepts_menu_slot: StdCell<bool>,
    menu_slots: RefCell<Vec<PageEntry<gtk::Box>>>,
    pub(crate) tools: gtk::Box,
    /// Toolbar items at the leading end, after the way back.
    pub(crate) leading_tools: gtk::Box,
    tool_count: StdCell<usize>,
    pub(crate) version: Version,
    next: StdCell<u64>,
}

impl Page {
    pub(crate) fn new() -> Rc<Self> {
        let tools = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let leading_tools = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        Rc::new(Self {
            titles: RefCell::new(Vec::new()),
            backs: RefCell::new(Vec::new()),
            title_widgets: RefCell::new(Vec::new()),
            hidden: RefCell::new(Vec::new()),
            accepts_menu_slot: StdCell::new(false),
            menu_slots: RefCell::new(Vec::new()),
            tools,
            leading_tools,
            tool_count: StdCell::new(0),
            version: Version::new(),
            next: StdCell::new(1),
        })
    }

    fn token(&self) -> u64 {
        let token = self.next.get();
        self.next.set(token + 1);
        token
    }

    fn register<T: 'static>(
        self: &Rc<Self>,
        list: impl Fn(&Page) -> &RefCell<Vec<(u64, Vec<crate::reactive::Cell<bool>>, T)>> + 'static,
        shown: Vec<crate::reactive::Cell<bool>>,
        item: T,
    ) {
        let token = self.token();
        list(self).borrow_mut().push((token, shown, item));
        self.version.bump();
        let page = Rc::clone(self);
        on_cleanup(move || {
            list(&page).borrow_mut().retain(|(id, _, _)| *id != token);
            page.version.bump();
        });
    }

    /// A title for this page until the current scope ends.
    pub(crate) fn push_title(
        self: &Rc<Self>,
        shown: Vec<crate::reactive::Cell<bool>>,
        title: Rc<dyn Fn() -> String>,
    ) {
        self.register(|page| &page.titles, shown, title);
    }

    pub(crate) fn push_back(
        self: &Rc<Self>,
        shown: Vec<crate::reactive::Cell<bool>>,
        back: Rc<dyn Fn()>,
    ) {
        self.register(|page| &page.backs, shown, back);
    }

    pub(crate) fn push_title_widget(
        self: &Rc<Self>,
        shown: Vec<crate::reactive::Cell<bool>>,
        widget: gtk::Widget,
    ) {
        self.register(|page| &page.title_widgets, shown, widget);
    }

    /// Hide this page's header while the current scope lasts, for content
    /// that brings headers of its own.
    pub(crate) fn hide_header(self: &Rc<Self>, shown: Vec<crate::reactive::Cell<bool>>) {
        let token = self.token();
        self.hidden.borrow_mut().push((token, shown));
        self.version.bump();
        let page = Rc::clone(self);
        on_cleanup(move || {
            page.hidden.borrow_mut().retain(|(id, _)| *id != token);
            page.version.bump();
        });
    }

    /// Allow nested containers that hide this page's header to host the
    /// window's unified menu bar inside their own native header bar.
    pub(crate) fn enable_menu_slot(&self) {
        self.accepts_menu_slot.set(true);
    }

    pub(crate) fn accepts_menu_slot(&self) -> bool {
        self.accepts_menu_slot.get()
    }

    /// Register a leading slot in an inner native header bar to host the
    /// window's unified menu bar while this scope is shown.
    pub(crate) fn push_menu_slot(
        self: &Rc<Self>,
        shown: Vec<crate::reactive::Cell<bool>>,
        slot: gtk::Box,
    ) {
        self.register(|page| &page.menu_slots, shown, slot);
    }

    /// A holder for toolbar items, removed when the current scope ends;
    /// `leading` ones stand after the way back.
    pub(crate) fn add_tools(self: &Rc<Self>, leading: bool) -> gtk::Box {
        let holder = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let area = if leading {
            self.leading_tools.clone()
        } else {
            self.tools.clone()
        };
        area.append(&holder);
        self.tool_count.set(self.tool_count.get() + 1);
        self.version.bump();
        let page = Rc::clone(self);
        let removed = holder.clone();
        on_cleanup(move || {
            area.remove(&removed);
            page.tool_count.set(page.tool_count.get() - 1);
            page.version.bump();
        });
        holder
    }

    pub(crate) fn title(&self) -> Option<String> {
        let titles = self.titles.borrow();
        let mut active: Option<crate::TextFn> = None;
        for (_, shown, title) in titles.iter() {
            if all_shown(shown) {
                active = Some(Rc::clone(title));
            }
        }
        drop(titles);
        active.map(|title| title())
    }

    pub(crate) fn back(&self) -> Option<Rc<dyn Fn()>> {
        let backs = self.backs.borrow();
        let mut active: Option<crate::Thunk> = None;
        for (_, shown, back) in backs.iter() {
            if all_shown(shown) {
                active = Some(Rc::clone(back));
            }
        }
        active
    }

    pub(crate) fn title_widget(&self) -> Option<gtk::Widget> {
        let widgets = self.title_widgets.borrow();
        let mut active: Option<gtk::Widget> = None;
        for (_, shown, widget) in widgets.iter() {
            if all_shown(shown) {
                active = Some(widget.clone());
            }
        }
        active
    }

    pub(crate) fn header_hidden(&self) -> bool {
        let mut hidden = false;
        for (_, shown) in self.hidden.borrow().iter() {
            if all_shown(shown) {
                hidden = true;
            }
        }
        hidden
    }

    pub(crate) fn menu_slot(&self) -> Option<gtk::Box> {
        let slots = self.menu_slots.borrow();
        let mut active: Option<gtk::Box> = None;
        for (_, shown, slot) in slots.iter() {
            if all_shown(shown) {
                active = Some(slot.clone());
            }
        }
        active
    }
}

/// `draft.field.set(value)`: an action that changes a session draft. A
/// whole number set on a `f64` field is that number.
pub fn session_set(ctx: &Ctx, field: Field, value: Value) {
    let host = host::host();
    let ty = host
        .def
        .sessions
        .get(field.session)
        .and_then(|session| session.fields.get(field.field))
        .map(|(_, ty, _)| ty);
    let value = match (ty, value) {
        (Some(crate::protocol::Type::Float), Value::Int(number)) => Value::Float(number as f64),
        (_, value) => value,
    };
    ctx.write(field, value);
}

/// `draft.field.toggle()` on a `bool`.
pub fn session_toggle(ctx: &Ctx, field: Field) {
    let on = ctx.peek(field) == Value::Bool(true);
    ctx.write(field, Value::Bool(!on));
}

/// `draft.field.push_str(text)`: the text after the field's.
pub fn session_push_str(ctx: &Ctx, field: Field, text: Value) {
    let mut value = match ctx.peek(field) {
        Value::Text(value) => value,
        _ => String::new(),
    };
    if let Value::Text(text) = text {
        value.push_str(&text);
    }
    ctx.write(field, Value::Text(value));
}

/// `draft.field.pop()`: the field's text without its last character.
pub fn session_pop(ctx: &Ctx, field: Field) {
    let mut value = match ctx.peek(field) {
        Value::Text(value) => value,
        _ => String::new(),
    };
    value.pop();
    ctx.write(field, Value::Text(value));
}

/// `draft.field.add(delta)` on an `i64`.
pub fn session_add(ctx: &Ctx, field: Field, delta: Value) {
    let current = match ctx.peek(field) {
        Value::Int(value) => value,
        _ => 0,
    };
    let delta = match delta {
        Value::Int(value) => value,
        _ => 0,
    };
    ctx.write(field, Value::Int(current.wrapping_add(delta)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_lru_caps_entries_and_evicts_least_recently_used() {
        let mut lru = BoundedLru::new(3);
        lru.insert("a".to_string(), 1.0);
        lru.insert("b".to_string(), 2.0);
        lru.insert("c".to_string(), 3.0);
        assert_eq!(lru.get(&"a".to_string()).copied(), Some(1.0));
        lru.insert("d".to_string(), 4.0);
        assert_eq!(lru.len(), 3);
        assert_eq!(lru.get(&"b".to_string()), None);
        assert_eq!(lru.get(&"a".to_string()).copied(), Some(1.0));
        assert_eq!(lru.get(&"c".to_string()).copied(), Some(3.0));
        assert_eq!(lru.get(&"d".to_string()).copied(), Some(4.0));
    }

    #[test]
    fn bounded_lru_respects_256_cap() {
        let mut lru = BoundedLru::new(BOUNDED_CACHE_CAP);
        for i in 0..400 {
            lru.insert(format!("k{i}"), i as f64);
        }
        assert_eq!(lru.len(), BOUNDED_CACHE_CAP);
        assert_eq!(lru.get(&"k0".to_string()), None);
        assert_eq!(lru.get(&"k399".to_string()).copied(), Some(399.0));
    }
}
