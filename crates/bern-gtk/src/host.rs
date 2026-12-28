//! The engine behind the in-process interface, and the application's
//! lifetime.
//!
//! Callbacks arrive on engine and channel threads; their bytes are copied
//! and handled on the GTK main thread in arrival order. Engine state is
//! mirrored into one cell per field, updated per revision in one batch.

use crate::protocol::{Reader, Value, Writer, decode_state_field, encode};
use crate::reactive::{Cell, batch};
use crate::windows::Win;
use crate::{
    AppDef, BytesFn, Ctx, Done, Failure, StartEngine, media, session, snapshot, text, windows,
};
use adw::prelude::*;
use bern_ffi::{BernApp, BernBuffer, BernCallbacks};
use std::cell::{Cell as StdCell, OnceCell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::rc::{Rc, Weak};
use std::sync::Mutex;

struct Reply {
    window: Weak<Win>,
    done: Option<Done>,
}

pub(crate) struct Host {
    app: StdCell<*mut BernApp>,
    pub(crate) def: &'static AppDef,
    engine: Vec<Cell<Value>>,
    revision: StdCell<u64>,
    replies: RefCell<HashMap<u64, Reply>>,
    next: StdCell<u64>,
    queries: RefCell<HashMap<u64, BytesFn>>,
    pub(crate) engine_id: RefCell<String>,
    pub(crate) application: OnceCell<adw::Application>,
}

thread_local! {
    static HOST: OnceCell<Rc<Host>> = const { OnceCell::new() };
}

pub(crate) fn host() -> Rc<Host> {
    HOST.with(|host| Rc::clone(host.get().expect("the Bern host is running")))
}

pub(crate) fn engine_value(field: usize) -> Value {
    HOST.with(|host| {
        host.get()
            .and_then(|host| host.engine.get(field).map(Cell::get))
            .unwrap_or(Value::Unit)
    })
}

/// Bytes the frontend passes in: a pointer and a length for one call.
pub(crate) fn with_bytes<R>(bytes: &[u8], body: impl FnOnce(*const u8, usize) -> R) -> R {
    body(bytes.as_ptr(), bytes.len())
}

/// Copy and release a buffer returned by the runtime.
pub(crate) fn take(buffer: BernBuffer) -> Vec<u8> {
    let bytes = if buffer.ptr.is_null() || buffer.len == 0 {
        Vec::new()
    } else {
        // SAFETY: the runtime returned `len` readable bytes.
        unsafe { std::slice::from_raw_parts(buffer.ptr, buffer.len) }.to_vec()
    };
    // SAFETY: the buffer came from the runtime and is released once.
    unsafe { bern_ffi::bern_buffer_free(buffer) };
    bytes
}

/// `0` or `1, code, message`.
pub(crate) fn status(bytes: &[u8]) -> Result<Reader<'_>, Failure> {
    let mut reader = Reader::new(bytes);
    match reader.u8() {
        Ok(0) => Ok(reader),
        Ok(_) => Err(read_failure(&mut reader)),
        Err(error) => Err(Failure::new("invalid_reply", error.0)),
    }
}

pub(crate) fn read_failure(reader: &mut Reader<'_>) -> Failure {
    Failure::new(
        reader.text().unwrap_or_else(|_| "ui_failed".into()),
        reader.text().unwrap_or_default(),
    )
}

/// Run `work` on the GTK main thread after the current call returns.
fn deliver(work: impl FnOnce() + Send + 'static) {
    let work = Mutex::new(Some(work));
    glib::idle_add_full(glib::Priority::DEFAULT, move || {
        if let Some(work) = work.lock().ok().and_then(|mut work| work.take()) {
            // A failing callback must not take the application down with it.
            if let Err(payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)) {
                let message = payload
                    .downcast_ref::<&str>()
                    .map(|text| text.to_string())
                    .or_else(|| payload.downcast_ref::<String>().cloned())
                    .unwrap_or_default();
                let line = format!("a runtime callback failed: {message}");
                bern_ffi::logs::frontend_log(bern_ffi::logs::Level::Error, "bern.gtk", &line);
                eprintln!("bern: {line}");
            }
        }
        glib::ControlFlow::Break
    });
}

fn copy(bytes: *const u8, len: usize) -> Vec<u8> {
    if bytes.is_null() || len == 0 {
        Vec::new()
    } else {
        // SAFETY: the runtime passes `len` readable bytes for this call.
        unsafe { std::slice::from_raw_parts(bytes, len) }.to_vec()
    }
}

extern "C" fn on_state(_: *mut c_void, bytes: *const u8, len: usize) {
    let bytes = copy(bytes, len);
    deliver(move || host().receive_state(&bytes));
}

extern "C" fn on_reply(_: *mut c_void, token: u64, bytes: *const u8, len: usize) {
    let bytes = copy(bytes, len);
    deliver(move || host().receive_reply(token, &bytes));
}

extern "C" fn on_session_request(_: *mut c_void, request: u64, bytes: *const u8, len: usize) {
    let bytes = copy(bytes, len);
    deliver(move || session::handle(request, &bytes));
}

extern "C" fn on_media_request(_: *mut c_void, bytes: *const u8, len: usize) {
    let bytes = copy(bytes, len);
    deliver(move || media::request(&bytes));
}

extern "C" fn on_media_state(_: *mut c_void, bytes: *const u8, len: usize) {
    let bytes = copy(bytes, len);
    deliver(move || media::receive_state(&bytes));
}

extern "C" fn on_query(_: *mut c_void, subscription: u64, bytes: *const u8, len: usize) {
    let bytes = copy(bytes, len);
    deliver(move || {
        let receive = host().queries.borrow().get(&subscription).cloned();
        if let Some(receive) = receive {
            receive(&bytes);
        }
    });
}

impl Host {
    pub(crate) fn app(&self) -> *mut BernApp {
        self.app.get()
    }

    fn receive_state(&self, bytes: &[u8]) {
        let mut reader = Reader::new(bytes);
        let (Ok(revision), Ok(count)) = (reader.u64(), reader.u32()) else {
            return;
        };
        if revision < self.revision.get() {
            return;
        }
        self.revision.set(revision);
        let state = &self.def.descriptor.state;
        let types = &self.def.descriptor.types;
        let mut changes = Vec::new();
        for _ in 0..count {
            let Ok(field) = reader.u32() else { return };
            let index = field as usize;
            let Some(spec) = state.get(index) else {
                return;
            };
            let prev = self.engine.get(index).map(Cell::peek);
            match decode_state_field(prev.as_ref(), spec, types, &mut reader) {
                Ok(value) => changes.push((index, value)),
                Err(_) => return,
            }
        }
        batch(|| {
            for (field, value) in changes {
                self.engine[field].set(value);
            }
        });
        snapshot::schedule();
    }

    fn receive_reply(&self, token: u64, bytes: &[u8]) {
        let Some(reply) = self.replies.borrow_mut().remove(&token) else {
            return;
        };
        let mut reader = Reader::new(bytes);
        let result = match (reader.u8(), reader.u64()) {
            (Ok(0), Ok(_)) => Ok(()),
            (Ok(_), Ok(_)) => Err(read_failure(&mut reader)),
            _ => Err(Failure::new("invalid_reply", "malformed reply")),
        };
        if let Err(failure) = &result
            && let Some(window) = reply.window.upgrade()
        {
            window.fail(failure);
        }
        if let Some(done) = reply.done {
            done(result);
        }
        snapshot::schedule();
    }

    /// A reply token for a command whose failure shows in `window`.
    pub(crate) fn token(&self, window: Option<&Rc<Win>>, done: Option<Done>) -> u64 {
        let token = self.next.get();
        self.next.set(token + 1);
        self.replies.borrow_mut().insert(
            token,
            Reply {
                window: window.map(Rc::downgrade).unwrap_or_default(),
                done,
            },
        );
        token
    }

    pub(crate) fn open_query(&self, subscription: u64, receive: BytesFn) {
        self.queries.borrow_mut().insert(subscription, receive);
    }

    pub(crate) fn close_query(&self, subscription: u64) {
        self.queries.borrow_mut().remove(&subscription);
    }
}

/// Dispatch engine command `command` with its arguments. The outcome goes
/// to `done`; a failure also shows in the context's window.
pub fn dispatch(ctx: &Ctx, command: usize, args: Vec<Value>, done: Option<Done>) {
    let host = host();
    let Some(spec) = host.def.descriptor.commands.get(command) else {
        return;
    };
    let mut writer = Writer::new();
    for (value, param) in args.iter().zip(&spec.params) {
        encode(value, &param.ty, &host.def.descriptor.types, &mut writer);
    }
    let token = host.token(ctx.window_of(), done);
    with_bytes(&writer.bytes, |ptr, len| {
        // SAFETY: the handle is live while the application runs; the
        // parameter bytes are valid for this call.
        unsafe { bern_ffi::bern_app_dispatch(host.app(), command as u32, ptr, len, token) }
    });
}

/// A drop area that takes files the system hands the application: its
/// token, the kinds it takes and what it does with a file.
type Opener = (u64, &'static str, crate::features::Give);

thread_local! {
    /// Drop areas that take the files the system hands the application:
    /// the kinds each takes and what it does with a file.
    static OPENERS: RefCell<Vec<Opener>> = const { RefCell::new(Vec::new()) };
    /// Files that arrived while no drop area took them.
    static WAITING: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static NEXT_OPENER: StdCell<u64> = const { StdCell::new(1) };
}

/// A drop area with `opens: true` takes the files the system hands the
/// application while the current scope lasts; files that waited for one
/// arrive now.
pub(crate) fn add_opener(kinds: &'static str, give: Rc<dyn Fn(String)>) {
    let token = NEXT_OPENER.with(|next| {
        let token = next.get();
        next.set(token + 1);
        token
    });
    OPENERS.with(|openers| openers.borrow_mut().push((token, kinds, Rc::clone(&give))));
    crate::reactive::on_cleanup(move || {
        OPENERS.with(|openers| openers.borrow_mut().retain(|(id, _, _)| *id != token));
    });
    let waiting: Vec<String> = WAITING.with(|waiting| {
        let mut waiting = waiting.borrow_mut();
        let (taken, kept) = waiting
            .drain(..)
            .partition(|url| crate::features::accepts(url, kinds));
        *waiting = kept;
        taken
    });
    if !waiting.is_empty() {
        glib::idle_add_local_once(move || {
            for url in waiting {
                give(url);
            }
        });
    }
}

/// Files the system hands the application, as from a file manager's “Open
/// With”: the newest drop area that takes the kind gets each, else the
/// engine when `[[app.opens]]` declares it; the primary window comes
/// forward, and the other files wait for a drop area to appear.
fn open_files(files: &[gio::File]) {
    windows::reopen_primary();
    let opens = host().def.opens;
    for file in files {
        let url = file.uri().to_string();
        let taker = OPENERS.with(|openers| {
            openers
                .borrow()
                .iter()
                .rev()
                .find(|(_, kinds, _)| crate::features::accepts(&url, kinds))
                .map(|(_, _, give)| Rc::clone(give))
        });
        match taker {
            Some(give) => give(url),
            None if !opens.is_empty() && crate::features::accepts(&url, opens) => {
                bern_ffi::files::opened(&url);
            }
            None => WAITING.with(|waiting| waiting.borrow_mut().push(url)),
        }
    }
}

/// The context menu items of `[[app.opens]]` in GNOME's Files, which reads
/// them only from the user's own scripts folder. Written for the installed
/// application alone, in the interface language, and each removes itself
/// once the application is gone.
fn write_file_scripts(def: &AppDef) {
    let Ok(program) = std::env::current_exe() else {
        return;
    };
    if !program.starts_with(std::path::Path::new("/opt").join(def.bundle_id)) {
        return;
    }
    let folder = glib::user_data_dir().join("nautilus/scripts");
    let language = text::language();
    let quoted = format!("'{}'", program.display().to_string().replace('\'', r"'\''"));
    let script = format!(
        "#!/bin/sh\n[ -x {quoted} ] || {{ rm -f -- \"$0\"; exit 0; }}\nexec {quoted} \"$@\"\n"
    );
    for texts in def.file_menus {
        let there = |name: &str| folder.join(name.replace('/', "-"));
        if texts.iter().any(|(_, name)| there(name).exists()) {
            continue;
        }
        let chosen = texts
            .iter()
            .find(|(tag, _)| *tag == language)
            .or(texts.first());
        let Some((_, name)) = chosen else {
            continue;
        };
        let written = std::fs::create_dir_all(&folder)
            .and_then(|()| std::fs::write(there(name), &script))
            .and_then(|()| {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(there(name), std::fs::Permissions::from_mode(0o755))
            });
        if let Err(error) = written {
            eprintln!("bern: cannot write the file manager's script: {error}");
        }
    }
}

/// Make the application what opens its media types, when the desktop knows
/// it from an installed entry.
fn make_default_opener() {
    let def = host().def;
    let entry = format!("{}.desktop", def.bundle_id);
    let found = gio::AppInfo::all()
        .into_iter()
        .find(|app| app.id().is_some_and(|id| id == entry));
    let Some(app) = found else {
        eprintln!("bern: {entry} is not installed");
        return;
    };
    for kind in def.opened_types {
        if let Err(error) = app.set_as_default_for_type(kind) {
            eprintln!("bern: cannot open {kind} by default: {error}");
        }
    }
}

/// The directory of the declared resources, next to the executable.
pub(crate) fn resources_dir() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("resources")))
        .filter(|dir| dir.is_dir())
        .map(|dir| dir.display().to_string())
        .unwrap_or_default()
}

fn start_engine(host: &Host, start: StartEngine) -> Result<(), String> {
    let callbacks = BernCallbacks {
        context: std::ptr::null_mut(),
        on_state,
        on_reply,
        on_session_request,
        on_media_request,
        on_media_state,
        on_query,
    };
    let mut error = BernBuffer {
        ptr: std::ptr::null_mut(),
        len: 0,
        capacity: 0,
    };
    #[cfg(feature = "script")]
    crate::script::start();
    let app = start(callbacks, &resources_dir(), &mut error);
    if app.is_null() {
        #[cfg(feature = "script")]
        crate::script::stop();
        return Err(String::from_utf8_lossy(&take(error)).into_owned());
    }
    host.app.set(app);
    // SAFETY: the handle was just created.
    *host.engine_id.borrow_mut() =
        String::from_utf8_lossy(&take(unsafe { bern_ffi::bern_app_engine_id(app) })).into_owned();
    // SAFETY: as above.
    host.receive_state(&take(unsafe { bern_ffi::bern_app_snapshot(app) }));
    Ok(())
}

/// Bern's icon names are Adwaita's. Other themes, such as Breeze on KDE,
/// lack many of them or draw them in colors of their own, so wherever
/// Adwaita is installed the application keeps it, as libadwaita's widgets
/// expect.
fn keep_adwaita_icons() {
    let Some(display) = gtk::gdk::Display::default() else {
        return;
    };
    let installed = gtk::IconTheme::for_display(&display)
        .search_path()
        .iter()
        .any(|dir| dir.join("Adwaita").join("index.theme").is_file());
    // The display's own icon theme follows this setting; it takes no name
    // of its own.
    if installed {
        gtk::Settings::for_display(&display).set_gtk_icon_theme_name(Some("Adwaita"));
    }
}

thread_local! {
    /// Active non-default icon name chosen by `WindowSet(icon:)`.
    static ACTIVE_ALTERNATE_ICON: RefCell<Option<&'static str>> = const { RefCell::new(None) };
}

/// Set or clear an explicit alternate icon override from `WindowSet(icon:)`,
/// then apply the effective window icon.
pub(crate) fn set_window_icon_override(name: Option<&'static str>) {
    ACTIVE_ALTERNATE_ICON.with(|slot| *slot.borrow_mut() = name);
    sync_app_icon();
}

/// Apply the current application icon to GTK defaults and all open windows:
/// any explicit `WindowSet(icon:)` alternate icon takes precedence; otherwise
/// `<bundle_id>-dark` is chosen in dark mode when installed.
pub(crate) fn sync_app_icon() {
    let override_name = ACTIVE_ALTERNATE_ICON.with(|slot| *slot.borrow());
    let bundle_id = host().def.bundle_id;
    let chosen: String = match override_name {
        Some(name) => name.to_string(),
        None => {
            let dark_name = format!("{bundle_id}-dark");
            let use_dark = crate::theme::is_dark()
                && gtk::gdk::Display::default().is_some_and(|display| {
                    gtk::IconTheme::for_display(&display).has_icon(&dark_name)
                });
            if use_dark {
                dark_name
            } else {
                bundle_id.to_string()
            }
        }
    };
    gtk::Window::set_default_icon_name(&chosen);
    for window in gtk::Window::list_toplevels() {
        if let Ok(window) = window.downcast::<gtk::Window>() {
            window.set_icon_name(Some(&chosen));
        }
    }
}

/// The application icon: `icons/<bundle id>.png` beside the executable joins
/// the icon theme's search path, and windows take it as their icon.
fn install_icon(bundle_id: &str) {
    let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("icons")))
        .filter(|dir| dir.is_dir())
    else {
        return;
    };
    if let Some(display) = gtk::gdk::Display::default() {
        let theme = gtk::IconTheme::for_display(&display);
        theme.add_search_path(&dir);
        if !theme.has_icon(bundle_id) {
            eprintln!(
                "bern: the application icon {bundle_id}.png is missing from {}",
                dir.display()
            );
        }
    }
    crate::theme::watch();
    sync_app_icon();
}

/// Accent colors from the brand color, for libadwaita's named colors.
fn brand_css(red: u8, green: u8, blue: u8) -> String {
    let color = format!("rgb({red},{green},{blue})");
    crate::theme::named_colors(&[("accent_bg_color", color.clone()), ("accent_color", color)])
}

/// Install the host of `def` on this thread: the interface language, and
/// one cell per engine state field at its type's default.
fn install(def: &'static AppDef) -> Rc<Host> {
    text::install(def.strings, def.languages, def.default_language);
    let engine = def
        .descriptor
        .state
        .iter()
        .map(|field| {
            Cell::new(Value::default_for(&field.ty, &def.descriptor.types).unwrap_or(Value::Unit))
        })
        .collect();
    let shared = Rc::new(Host {
        app: StdCell::new(std::ptr::null_mut()),
        engine,
        revision: StdCell::new(0),
        replies: RefCell::new(HashMap::new()),
        next: StdCell::new(1),
        queries: RefCell::new(HashMap::new()),
        engine_id: RefCell::new(String::new()),
        application: OnceCell::new(),
        def,
    });
    HOST.with(|cell| {
        let _ = cell.set(Rc::clone(&shared));
    });
    shared
}

/// Run the application: start the engine, open the initial windows and
/// keep running until the application quits.
/// What the engine asks of the desktop: the clipboard, on the main
/// thread, where GDK lives.
struct Services;

fn json_escape(value: &str, out: &mut String) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn fonts_json(entries: &[(String, Option<String>)]) -> String {
    let mut out = String::from("[");
    for (index, (family, path)) in entries.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str("{\"family\":");
        json_escape(family, &mut out);
        out.push_str(",\"path\":");
        match path {
            Some(path) => json_escape(path, &mut out),
            None => out.push_str("null"),
        }
        out.push('}');
    }
    out.push(']');
    out
}

fn scan_font_dir(dir: &std::path::Path, entries: &mut Vec<(String, Option<String>)>) {
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    for item in read.flatten() {
        let path = item.path();
        if path.is_dir() {
            scan_font_dir(&path, entries);
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase());
        if !matches!(ext.as_deref(), Some("ttf" | "otf" | "ttc" | "otc")) {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let family = stem.split('-').next().unwrap_or(stem).replace('_', " ");
        let family = family.trim();
        if !family.is_empty() {
            entries.push((family.to_string(), Some(path.display().to_string())));
        }
    }
}

fn enumerate_system_fonts() -> String {
    let mut entries: Vec<(String, Option<String>)> = Vec::new();
    if let Ok(output) = std::process::Command::new("fc-list")
        .args(["--format=%{family}\t%{file}\n"])
        .output()
        && output.status.success()
    {
        let stdout = String::from_utf8_lossy(&output.stdout);
        for line in stdout.lines() {
            let Some((families, file)) = line.split_once('\t') else {
                continue;
            };
            let family = families.split(',').next().unwrap_or("").trim();
            let file = file.trim();
            if !family.is_empty() {
                entries.push((
                    family.to_string(),
                    (!file.is_empty()).then(|| file.to_string()),
                ));
            }
        }
    }
    if entries.is_empty() {
        let mut dirs = vec![
            std::path::PathBuf::from("/usr/share/fonts"),
            std::path::PathBuf::from("/usr/local/share/fonts"),
        ];
        if let Ok(home) = std::env::var("HOME") {
            let home = std::path::PathBuf::from(home);
            dirs.push(home.join(".local/share/fonts"));
            dirs.push(home.join(".fonts"));
        }
        for dir in dirs {
            scan_font_dir(&dir, &mut entries);
        }
    }
    fonts_json(&entries)
}

fn refresh_pango_font_map() {
    type GetDefaultFn = unsafe extern "C" fn() -> *mut std::ffi::c_void;
    type FcTypeFn = unsafe extern "C" fn() -> glib::ffi::GType;
    type ConfigChangedFn = unsafe extern "C" fn(*mut std::ffi::c_void);
    static PANGO_FNS: std::sync::OnceLock<
        Option<(GetDefaultFn, Option<FcTypeFn>, ConfigChangedFn)>,
    > = std::sync::OnceLock::new();
    let fns = *PANGO_FNS.get_or_init(|| unsafe {
        let flags = libc::RTLD_LAZY | libc::RTLD_LOCAL;
        let cairo_lib = libc::dlopen(c"libpangocairo-1.0.so.0".as_ptr(), flags);
        let ft2_lib = libc::dlopen(c"libpangoft2-1.0.so.0".as_ptr(), flags);
        if cairo_lib.is_null() || ft2_lib.is_null() {
            return None;
        }
        let get_default = libc::dlsym(cairo_lib, c"pango_cairo_font_map_get_default".as_ptr());
        let fc_type = libc::dlsym(ft2_lib, c"pango_fc_font_map_get_type".as_ptr());
        let config_changed = libc::dlsym(ft2_lib, c"pango_fc_font_map_config_changed".as_ptr());
        if get_default.is_null() || config_changed.is_null() {
            return None;
        }
        Some((
            std::mem::transmute::<*mut std::ffi::c_void, GetDefaultFn>(get_default),
            (!fc_type.is_null())
                .then(|| std::mem::transmute::<*mut std::ffi::c_void, FcTypeFn>(fc_type)),
            std::mem::transmute::<*mut std::ffi::c_void, ConfigChangedFn>(config_changed),
        ))
    });
    if let Some((get_default, fc_type, config_changed)) = fns {
        unsafe {
            let map = get_default();
            if !map.is_null() {
                let is_fc = match fc_type {
                    Some(get_type) => {
                        glib::gobject_ffi::g_type_check_instance_is_a(map.cast(), get_type()) != 0
                    }
                    None => true,
                };
                if is_fc {
                    config_changed(map);
                }
            }
        }
    }
    for toplevel in gtk::Window::list_toplevels() {
        if let Ok(window) = toplevel.downcast::<gtk::Window>() {
            window.queue_resize();
            window.queue_draw();
        }
    }
}

static REGISTERED_FONT_PATHS: Mutex<Vec<String>> = Mutex::new(Vec::new());

type FcConfigAppFontAddFileFn =
    unsafe extern "C" fn(*mut std::ffi::c_void, *const libc::c_char) -> libc::c_int;
type FcConfigAppFontClearFn = unsafe extern "C" fn(*mut std::ffi::c_void);

struct FontconfigFns {
    add_file: FcConfigAppFontAddFileFn,
    clear: FcConfigAppFontClearFn,
}

fn fontconfig_fns() -> Result<&'static FontconfigFns, bern_ffi::protocol::CommandError> {
    static FC_FNS: std::sync::OnceLock<Option<FontconfigFns>> = std::sync::OnceLock::new();
    FC_FNS
        .get_or_init(|| unsafe {
            let lib = libc::dlopen(
                c"libfontconfig.so.1".as_ptr(),
                libc::RTLD_LAZY | libc::RTLD_LOCAL,
            );
            if lib.is_null() {
                return None;
            }
            let add_sym = libc::dlsym(lib, c"FcConfigAppFontAddFile".as_ptr());
            let clear_sym = libc::dlsym(lib, c"FcConfigAppFontClear".as_ptr());
            if add_sym.is_null() || clear_sym.is_null() {
                return None;
            }
            Some(FontconfigFns {
                add_file: std::mem::transmute::<*mut std::ffi::c_void, FcConfigAppFontAddFileFn>(
                    add_sym,
                ),
                clear: std::mem::transmute::<*mut std::ffi::c_void, FcConfigAppFontClearFn>(
                    clear_sym,
                ),
            })
        })
        .as_ref()
        .ok_or_else(|| {
            bern_ffi::protocol::CommandError::new(
                "platform_unavailable",
                "libfontconfig.so.1 is unavailable",
            )
        })
}

fn normalize_gtk_font_path(path: &str) -> String {
    let p = std::path::Path::new(path);
    if let Ok(canon) = std::fs::canonicalize(p)
        && let Some(s) = canon.to_str()
    {
        return s.to_string();
    }
    if let (Some(parent), Some(file_name)) = (p.parent(), p.file_name()) {
        let base = if parent.as_os_str().is_empty() {
            std::env::current_dir()
                .ok()
                .and_then(|d| std::fs::canonicalize(d).ok())
        } else {
            std::fs::canonicalize(parent).ok()
        };
        if let Some(base) = base
            && let Some(s) = base.join(file_name).to_str()
        {
            return s.to_string();
        }
    }
    path.to_string()
}

fn run_on_main_thread<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, bern_ffi::protocol::CommandError> + Send + 'static,
) -> Result<T, bern_ffi::protocol::CommandError> {
    if glib::MainContext::default().is_owner() {
        f()
    } else {
        let (tx, rx) = std::sync::mpsc::channel();
        glib::MainContext::default().invoke(move || {
            let _ = tx.send(f());
        });
        rx.recv_timeout(std::time::Duration::from_secs(5))
            .map_err(|_| {
                bern_ffi::protocol::CommandError::new(
                    "platform_failed",
                    "timed out waiting for GTK main thread to update fonts",
                )
            })?
    }
}

fn rebuild_fontconfig_app_fonts(
    fc: &FontconfigFns,
    paths: &mut Vec<String>,
    required_path: Option<&str>,
) -> bool {
    paths.retain(|p| std::path::Path::new(p).is_file());
    unsafe {
        (fc.clear)(std::ptr::null_mut());
    }
    let mut required_ok = required_path.is_none();
    for entry in paths.iter() {
        let Ok(c_path) = std::ffi::CString::new(entry.as_str()) else {
            continue;
        };
        let ok = unsafe { (fc.add_file)(std::ptr::null_mut(), c_path.as_ptr()) } != 0;
        if required_path.is_some_and(|req| req == entry.as_str()) {
            required_ok = ok;
        }
    }
    required_ok
}

fn register_font_file(path: &str) -> Result<String, bern_ffi::protocol::CommandError> {
    let families = bern_ffi::platform::font_families_from_file(std::path::Path::new(path))?;
    let normalized = normalize_gtk_font_path(path);
    let c_path = std::ffi::CString::new(normalized.as_str()).map_err(|_| {
        bern_ffi::protocol::CommandError::new("invalid_path", "font path contains NUL byte")
    })?;
    let fc = fontconfig_fns()?;
    let raw_path = path.to_string();
    run_on_main_thread(move || {
        let result = {
            let mut registered = REGISTERED_FONT_PATHS
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            let already_registered = registered.iter().any(|p| p == &normalized);
            let has_stale = registered
                .iter()
                .any(|p| !std::path::Path::new(p).is_file());
            if already_registered || has_stale {
                if !already_registered {
                    registered.push(normalized.clone());
                }
                if !rebuild_fontconfig_app_fonts(fc, &mut registered, Some(normalized.as_str())) {
                    registered.retain(|p| p != &normalized);
                    Err(bern_ffi::protocol::CommandError::new(
                        "platform_failed",
                        format!("fontconfig rejected font file: {raw_path}"),
                    ))
                } else {
                    Ok(())
                }
            } else {
                let ok = unsafe { (fc.add_file)(std::ptr::null_mut(), c_path.as_ptr()) };
                if ok == 0 {
                    return Err(bern_ffi::protocol::CommandError::new(
                        "platform_failed",
                        format!("fontconfig rejected font file: {raw_path}"),
                    ));
                }
                registered.push(normalized);
                Ok(())
            }
        };
        refresh_pango_font_map();
        result
    })?;
    serde_json::to_string(&families).map_err(|error| {
        bern_ffi::protocol::CommandError::new("platform_failed", error.to_string())
    })
}

fn unregister_font_file(path: &str) -> Result<String, bern_ffi::protocol::CommandError> {
    if path.is_empty() {
        return Err(bern_ffi::protocol::CommandError::new(
            "invalid_path",
            "font path must not be empty",
        ));
    }
    let normalized = normalize_gtk_font_path(path);
    let fc = fontconfig_fns()?;
    let raw_path = path.to_string();
    run_on_main_thread(move || {
        {
            let mut registered = REGISTERED_FONT_PATHS
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            registered.retain(|p| p != &normalized && p != &raw_path);
            let _ = rebuild_fontconfig_app_fonts(fc, &mut registered, None);
        }
        refresh_pango_font_map();
        Ok(())
    })?;
    Ok(String::new())
}

fn reveal_in_file_manager(path: &str) -> Result<(), bern_ffi::protocol::CommandError> {
    let target = std::path::Path::new(path);
    if !target.exists() {
        return Err(bern_ffi::protocol::CommandError::new(
            "platform_failed",
            format!("path does not exist: {path}"),
        ));
    }
    let uri = gio::File::for_path(target).uri().to_string();
    if let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>) {
        let args = (vec![uri.clone()], "").to_variant();
        if bus
            .call_sync(
                Some("org.freedesktop.FileManager1"),
                "/org/freedesktop/FileManager1",
                "org.freedesktop.FileManager1",
                "ShowItems",
                Some(&args),
                None,
                gio::DBusCallFlags::NONE,
                2000,
                None::<&gio::Cancellable>,
            )
            .is_ok()
        {
            return Ok(());
        }
    }
    let folder = if target.is_dir() {
        target
    } else {
        target.parent().unwrap_or(target)
    };
    let folder_uri = gio::File::for_path(folder).uri().to_string();
    gio::AppInfo::launch_default_for_uri(&folder_uri, None::<&gio::AppLaunchContext>).map_err(
        |error| bern_ffi::protocol::CommandError::new("platform_failed", error.to_string()),
    )
}

impl bern_ffi::platform::Services for Services {
    fn request(
        &self,
        operation: &str,
        first: &str,
        _second: &str,
    ) -> Result<String, bern_ffi::protocol::CommandError> {
        match operation {
            "can_open_https" if first.starts_with("https://") => {
                Ok(if gio::AppInfo::default_for_uri_scheme("https").is_some() {
                    "yes"
                } else {
                    "no"
                }
                .into())
            }
            "open_https" if first.starts_with("https://") => {
                gio::AppInfo::launch_default_for_uri(first, None::<&gio::AppLaunchContext>)
                    .map(|()| String::new())
                    .map_err(|error| {
                        bern_ffi::protocol::CommandError::new(
                            "platform_unavailable",
                            error.to_string(),
                        )
                    })
            }
            "can_open_local_http" if bern_ffi::platform::is_loopback_http_url(first) => {
                Ok(if gio::AppInfo::default_for_uri_scheme("http").is_some() {
                    "yes"
                } else {
                    "no"
                }
                .into())
            }
            "open_local_http" if bern_ffi::platform::is_loopback_http_url(first) => {
                gio::AppInfo::launch_default_for_uri(first, None::<&gio::AppLaunchContext>)
                    .map(|()| String::new())
                    .map_err(|error| {
                        bern_ffi::protocol::CommandError::new(
                            "platform_unavailable",
                            error.to_string(),
                        )
                    })
            }
            "copy_text" => {
                let text = first.to_string();
                glib::MainContext::default().invoke(move || {
                    if let Some(display) = gtk::gdk::Display::default() {
                        display.clipboard().set_text(&text);
                    }
                });
                Ok(String::new())
            }
            "copy_image" => {
                let bytes = bern_ffi::platform::decode_base64(first).map_err(|error| {
                    bern_ffi::protocol::CommandError::new("platform_failed", error)
                })?;
                if bytes.is_empty() {
                    return Err(bern_ffi::protocol::CommandError::new(
                        "invalid_image",
                        "image data is empty",
                    ));
                }
                let set_texture = move || -> Result<(), bern_ffi::protocol::CommandError> {
                    let gbytes = glib::Bytes::from_owned(bytes);
                    let texture = gtk::gdk::Texture::from_bytes(&gbytes).map_err(|error| {
                        bern_ffi::protocol::CommandError::new("invalid_image", error.to_string())
                    })?;
                    if let Some(display) = gtk::gdk::Display::default() {
                        display.clipboard().set_texture(&texture);
                        Ok(())
                    } else {
                        Err(bern_ffi::protocol::CommandError::new(
                            "platform_unavailable",
                            "no active display for clipboard",
                        ))
                    }
                };
                if glib::MainContext::default().is_owner() {
                    set_texture()?;
                    return Ok(String::new());
                }
                let (tx, rx) =
                    std::sync::mpsc::channel::<Result<(), bern_ffi::protocol::CommandError>>();
                glib::MainContext::default().invoke(move || {
                    let _ = tx.send(set_texture());
                });
                rx.recv_timeout(std::time::Duration::from_secs(5))
                    .map_err(|_| {
                        bern_ffi::protocol::CommandError::new(
                            "platform_failed",
                            "timed out writing clipboard image",
                        )
                    })??;
                Ok(String::new())
            }
            "has_clipboard_image" => {
                let check = || -> String {
                    let has = gtk::gdk::Display::default().is_some_and(|display| {
                        let formats = display.clipboard().formats();
                        formats.contain_gtype(gtk::gdk::Texture::static_type())
                            || formats.contain_mime_type("image/png")
                            || formats.contain_mime_type("image/jpeg")
                            || formats.contain_mime_type("image/webp")
                            || formats.contain_mime_type("image/bmp")
                            || formats.contain_mime_type("image/tiff")
                    });
                    if has { "1" } else { "0" }.to_string()
                };
                if glib::MainContext::default().is_owner() {
                    return Ok(check());
                }
                let (tx, rx) = std::sync::mpsc::channel::<String>();
                glib::MainContext::default().invoke(move || {
                    let _ = tx.send(check());
                });
                rx.recv_timeout(std::time::Duration::from_secs(5))
                    .map_err(|_| {
                        bern_ffi::protocol::CommandError::new(
                            "platform_failed",
                            "timed out checking clipboard image",
                        )
                    })
            }
            "read_clipboard_image" => {
                if glib::MainContext::default().is_owner() {
                    return Err(bern_ffi::protocol::CommandError::new(
                        "platform_failed",
                        "cannot synchronously read clipboard on the UI thread",
                    ));
                }
                let (tx, rx) = std::sync::mpsc::channel::<String>();
                glib::MainContext::default().invoke(move || {
                    let Some(display) = gtk::gdk::Display::default() else {
                        let _ = tx.send(String::new());
                        return;
                    };
                    display.clipboard().read_texture_async(
                        None::<&gio::Cancellable>,
                        move |result| {
                            let payload = match result {
                                Ok(Some(texture)) => {
                                    let png = texture.save_to_png_bytes();
                                    bern_ffi::platform::encode_base64(png.as_ref())
                                }
                                _ => String::new(),
                            };
                            let _ = tx.send(payload);
                        },
                    );
                });
                rx.recv_timeout(std::time::Duration::from_secs(5))
                    .map_err(|_| {
                        bern_ffi::protocol::CommandError::new(
                            "platform_failed",
                            "timed out reading clipboard image",
                        )
                    })
            }
            "system_fonts" => Ok(enumerate_system_fonts()),
            "register_font" => register_font_file(first),
            "unregister_font" => unregister_font_file(first),
            "open_path" => {
                let target = std::path::Path::new(first);
                if !target.exists() {
                    return Err(bern_ffi::protocol::CommandError::new(
                        "platform_failed",
                        format!("path does not exist: {first}"),
                    ));
                }
                let uri = gio::File::for_path(target).uri().to_string();
                gio::AppInfo::launch_default_for_uri(&uri, None::<&gio::AppLaunchContext>)
                    .map(|()| String::new())
                    .map_err(|error| {
                        bern_ffi::protocol::CommandError::new("platform_failed", error.to_string())
                    })
            }
            "reveal_path" => reveal_in_file_manager(first).map(|()| String::new()),
            "make_default_opener" => {
                glib::MainContext::default().invoke(make_default_opener);
                Ok(String::new())
            }
            _ => Err(bern_ffi::protocol::CommandError::new(
                "platform_unavailable",
                format!("Linux has no `{operation}`"),
            )),
        }
    }
}

/// Pure decision logic for [`prefer_gl_renderer_before_init`].
#[cfg(any(target_os = "linux", test))]
pub(crate) fn should_prefer_gl_renderer(
    gtk_version: (u32, u32),
    gsk_renderer_env: Option<&str>,
    wayland_display_env: Option<&str>,
    gdk_backend_env: Option<&str>,
    software_gl_forced: bool,
    hardware_gpu_present: bool,
) -> bool {
    if gtk_version < (4, 16) {
        return false;
    }
    if gsk_renderer_env.is_some_and(|value| !value.trim().is_empty()) {
        return false;
    }
    if !wayland_display_env.is_some_and(|value| !value.trim().is_empty()) {
        return false;
    }
    if let Some(backends) = gdk_backend_env.map(str::trim).filter(|s| !s.is_empty()) {
        let allows_wayland = backends.split(',').any(|item| {
            let token = item.trim();
            token.eq_ignore_ascii_case("wayland") || token == "*"
        });
        if !allows_wayland {
            return false;
        }
    }
    !software_gl_forced && hardware_gpu_present
}

/// Checks whether environment overrides force software OpenGL rendering.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn software_gl_forced_from_env(
    libgl_always_software: Option<&str>,
    mesa_driver_override: Option<&str>,
    gdk_debug: Option<&str>,
) -> bool {
    if libgl_always_software.is_some_and(|value| {
        let trimmed = value.trim();
        trimmed == "1"
            || trimmed.eq_ignore_ascii_case("true")
            || trimmed.eq_ignore_ascii_case("yes")
    }) {
        return true;
    }
    if mesa_driver_override.is_some_and(|value| {
        let trimmed = value.trim();
        trimmed.eq_ignore_ascii_case("llvmpipe")
            || trimmed.eq_ignore_ascii_case("softpipe")
            || trimmed.eq_ignore_ascii_case("swrast")
    }) {
        return true;
    }
    if gdk_debug.is_some_and(|value| {
        value
            .split([',', ':'])
            .any(|token| token.trim().eq_ignore_ascii_case("gl-software"))
    }) {
        return true;
    }
    false
}

/// Pure check for whether a DRM render node's sysfs driver metadata indicates
/// the virtual `vgem` driver rather than a real hardware GPU.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn drm_driver_is_vgem(driver_link_name: Option<&str>, uevent: Option<&str>) -> bool {
    if driver_link_name.is_some_and(|driver| driver.trim().eq_ignore_ascii_case("vgem")) {
        return true;
    }
    if uevent.is_some_and(|content| {
        content.lines().any(|line| {
            line.trim()
                .strip_prefix("DRIVER=")
                .is_some_and(|driver| driver.trim().eq_ignore_ascii_case("vgem"))
        })
    }) {
        return true;
    }
    false
}

#[cfg(target_os = "linux")]
fn is_vgem_render_node(name: &str) -> bool {
    let device_dir = std::path::Path::new("/sys/class/drm")
        .join(name)
        .join("device");
    let link_name = std::fs::read_link(device_dir.join("driver"))
        .ok()
        .and_then(|target| target.file_name().map(|s| s.to_string_lossy().into_owned()));
    let uevent = std::fs::read_to_string(device_dir.join("uevent")).ok();
    drm_driver_is_vgem(link_name.as_deref(), uevent.as_deref())
}

#[cfg(target_os = "linux")]
fn has_hardware_gpu() -> bool {
    if let Ok(entries) = std::fs::read_dir("/dev/dri") {
        for entry in entries.flatten() {
            let file_name = entry.file_name();
            let Some(name) = file_name.to_str() else {
                continue;
            };
            if name.starts_with("renderD") && !is_vgem_render_node(name) {
                return true;
            }
        }
    }
    if std::path::Path::new("/proc/driver/nvidia/version").exists()
        && let Ok(entries) = std::fs::read_dir("/dev")
    {
        for entry in entries.flatten() {
            let file_name = entry.file_name();
            let Some(name) = file_name.to_str() else {
                continue;
            };
            if let Some(rest) = name.strip_prefix("nvidia")
                && !rest.is_empty()
                && rest.bytes().all(|b| b.is_ascii_digit())
            {
                return true;
            }
        }
    }
    false
}

/// Prefer GTK's OpenGL renderer (`GSK_RENDERER=gl`) before GTK initializes on
/// Linux Wayland sessions with hardware GPU acceleration and GTK >= 4.16.
///
/// Must be called as the very first statement of `main()`, before spawning any
/// threads or calling `gtk_init` / constructing `adw::Application`.
pub fn prefer_gl_renderer_before_init() {
    #[cfg(target_os = "linux")]
    {
        let gtk_version = (gtk::major_version(), gtk::minor_version());
        let gsk_renderer = std::env::var("GSK_RENDERER").ok();
        let wayland_display = std::env::var("WAYLAND_DISPLAY").ok();
        let gdk_backend = std::env::var("GDK_BACKEND").ok();
        let libgl_sw = std::env::var("LIBGL_ALWAYS_SOFTWARE").ok();
        let mesa_driver = std::env::var("MESA_LOADER_DRIVER_OVERRIDE").ok();
        let gdk_debug = std::env::var("GDK_DEBUG").ok();
        let software_gl = software_gl_forced_from_env(
            libgl_sw.as_deref(),
            mesa_driver.as_deref(),
            gdk_debug.as_deref(),
        );
        let hw_gpu = has_hardware_gpu();
        if should_prefer_gl_renderer(
            gtk_version,
            gsk_renderer.as_deref(),
            wayland_display.as_deref(),
            gdk_backend.as_deref(),
            software_gl,
            hw_gpu,
        ) {
            // SAFETY: Called as the first line of `main()` while single-threaded,
            // before spawning any threads or initializing GTK / `adw::Application`.
            unsafe {
                std::env::set_var("GSK_RENDERER", "gl");
            }
        }
    }
}

pub fn run(def: AppDef, start: StartEngine) -> glib::ExitCode {
    // The definition lives as long as the process.
    let def: &'static AppDef = Box::leak(Box::new(def));
    let shared = install(def);
    let application = adw::Application::builder()
        .application_id(shared.def.bundle_id)
        .flags(gio::ApplicationFlags::HANDLES_OPEN)
        .build();
    let _ = shared.application.set(application.clone());
    // Started at login (“Open at Login” of the status item): no window, and
    // a running instance stays as it is.
    let at_login =
        def.status_item.is_some() && std::env::args().skip(1).any(|arg| arg == "--at-login");
    let start = RefCell::new(Some(start));
    let hold = RefCell::new(None);
    let failed = Rc::new(StdCell::new(false));
    let failed_startup = Rc::clone(&failed);
    application.connect_startup(move |application| {
        snapshot::apply_appearance();
        keep_adwaita_icons();
        install_icon(host().def.bundle_id);
        crate::icons::install(host().def.id, host().def.fingerprint, host().def.app_icons);
        crate::style::install(host().def.styles, host().def.text_styles);
        if host()
            .def
            .theme
            .as_ref()
            .and_then(|t| t.dynamic_color)
            .is_none()
            && let Some((red, green, blue)) = host().def.brand_seed
        {
            let provider = gtk::CssProvider::new();
            provider.load_from_string(&brand_css(red, green, blue));
            if let Some(display) = gtk::gdk::Display::default() {
                gtk::style_context_add_provider_for_display(
                    &display,
                    &provider,
                    gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
                );
            }
        }
        let Some(start) = start.borrow_mut().take() else {
            return;
        };
        bern_ffi::platform::install(Services);
        bern_ffi::overlay::install(crate::overlay::Overlays);
        if let Err(message) = start_engine(&host(), start) {
            bern_ffi::logs::frontend_log(bern_ffi::logs::Level::Error, "bern.gtk", &message);
            eprintln!("bern: {message}");
            failed_startup.set(true);
            windows::show_startup_error(application, &message);
            return;
        }
        media::attach_executor();
        windows::install_actions(application);
        let def = host().def;
        if let Some(item) = &def.status_item {
            crate::status::show(item);
        }
        write_file_scripts(def);
        // The engine keeps running without windows, as the session's
        // entries may still use it; activating the application again
        // opens the primary window.
        *hold.borrow_mut() = Some(application.hold());
    });
    let opened = StdCell::new(false);
    let failed_activate = Rc::clone(&failed);
    application.connect_activate(move |_| {
        if failed_activate.get() {
            return;
        }
        if opened.replace(true) {
            windows::reopen_primary();
        } else if !at_login {
            windows::open_initial();
        }
    });
    let opened_files = Rc::clone(&failed);
    application.connect_open(move |_, files, _| {
        if !opened_files.get() {
            open_files(files);
        }
    });
    application.connect_shutdown(|_| {
        let host = host();
        windows::destroy_warm_pool();
        crate::lazy::flush_deferred_disposes();
        media::detach_executor();
        #[cfg(feature = "script")]
        crate::script::stop();
        let app = host.app.replace(std::ptr::null_mut());
        if !app.is_null() {
            // SAFETY: the handle is live and not used afterwards.
            unsafe { bern_ffi::bern_app_stop(app) };
        }
    });
    // Files given on the command line, as a desktop entry's `%U` passes
    // them, open in the running instance; GTK's own options are not taken.
    let args: Vec<String> = std::env::args()
        .take(1)
        .chain(std::env::args().skip(1).filter(|arg| !arg.starts_with('-')))
        .collect();
    // Registering runs `startup`, so it comes after the handlers above. A
    // second instance leaves before the application is finalized, which
    // would warn that `run` did not end its registration.
    if at_login
        && application.register(None::<&gio::Cancellable>).is_ok()
        && application.is_remote()
    {
        std::process::exit(0);
    }
    application.run_with_args(&args)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::protocol::{EnumDef, ProtocolDescriptor, StateField, Type, TypeTable, VariantDef};
    use crate::reactive::{Scope, effect};

    /// An application that declares nothing, for a test to fill in.
    pub(crate) fn app() -> AppDef {
        AppDef {
            id: "test",
            bundle_id: "org.bern.Test",
            name: "app.name",
            version: "1.0",
            fingerprint: 0,
            languages: &["en"],
            default_language: "en",
            strings: &[],
            descriptor: ProtocolDescriptor {
                descriptor_version: 1,
                namespace: "test".into(),
                version: 1,
                types: TypeTable::default(),
                state: Vec::new(),
                commands: Vec::new(),
                events: Vec::new(),
                modules: Vec::new(),
            },
            types: TypeTable::default(),
            sessions: Vec::new(),
            windows: Vec::new(),
            primary: "main",
            players: Vec::new(),
            compact_below: None,
            medium_below: None,
            expanded_below: None,
            brand_seed: None,
            styles: &[],
            app_icons: &[],
            text_styles: &[],
            theme: None,
            file_kinds: &[],
            opens: "",
            opened_types: &[],
            file_menus: &[],
            status_item: None,
            menu_bar: None,
        }
    }

    /// The host of `def` on this test's thread, without an engine or a
    /// display.
    pub(crate) fn start(def: AppDef) -> Rc<Host> {
        install(Box::leak(Box::new(def)))
    }

    /// An enum whose variants have no payload.
    pub(crate) fn unit_enum(name: &str, variants: &[&str]) -> EnumDef {
        EnumDef {
            name: name.into(),
            variants: variants
                .iter()
                .map(|variant| VariantDef {
                    name: variant.to_string(),
                    fields: Vec::new(),
                    label: None,
                })
                .collect(),
        }
    }

    /// A host whose engine state is a count and a title.
    fn counter() -> Rc<Host> {
        let mut def = app();
        def.descriptor.state = ["count", "title"]
            .into_iter()
            .zip([Type::Int, Type::Text])
            .map(|(name, ty)| StateField {
                name: name.into(),
                ty,
                doc: String::new(),
                content: false,
                stream: false,
                keyed: None,
                per_session: false,
            })
            .collect();
        start(def)
    }

    /// A state update of `revision` changing `changes`, encoded with the
    /// declared field types.
    fn update(host: &Host, revision: u64, changes: &[(u32, Value)]) -> Vec<u8> {
        let mut writer = Writer::new();
        writer.u64(revision);
        writer.u32(changes.len() as u32);
        for (field, value) in changes {
            writer.u32(*field);
            let ty = &host.def.descriptor.state[*field as usize].ty;
            encode(value, ty, &host.def.descriptor.types, &mut writer);
        }
        writer.bytes
    }

    #[test]
    fn engine_state_starts_at_the_defaults() {
        counter();
        assert_eq!(engine_value(0), Value::Int(0));
        assert_eq!(engine_value(1), Value::Text(String::new()));
        assert_eq!(engine_value(2), Value::Unit);
    }

    #[test]
    fn state_updates_apply_in_one_batch() {
        let host = counter();
        let runs = Rc::new(StdCell::new(0));
        let scope = Scope::detached();
        let counted = Rc::clone(&runs);
        scope.run(|| {
            effect(move || {
                engine_value(0);
                engine_value(1);
                counted.set(counted.get() + 1);
            })
        });
        host.receive_state(&update(
            &host,
            1,
            &[(0, Value::Int(3)), (1, Value::Text("Inbox".into()))],
        ));
        assert_eq!(engine_value(0), Value::Int(3));
        assert_eq!(engine_value(1), Value::Text("Inbox".into()));
        assert_eq!(runs.get(), 2);
        scope.dispose();
    }

    #[test]
    fn older_revisions_are_ignored() {
        let host = counter();
        host.receive_state(&update(&host, 5, &[(0, Value::Int(5))]));
        host.receive_state(&update(&host, 4, &[(0, Value::Int(4))]));
        assert_eq!(engine_value(0), Value::Int(5));
        host.receive_state(&update(&host, 6, &[(1, Value::Text("Later".into()))]));
        assert_eq!(engine_value(0), Value::Int(5));
        assert_eq!(engine_value(1), Value::Text("Later".into()));
    }

    #[test]
    fn malformed_updates_change_nothing() {
        let host = counter();
        host.receive_state(&update(&host, 1, &[(0, Value::Int(1))]));
        // A valid change followed by a field the engine does not have.
        let mut unknown = Writer::new();
        unknown.u64(2);
        unknown.u32(2);
        unknown.u32(0);
        unknown.i64(2);
        unknown.u32(9);
        unknown.i64(9);
        host.receive_state(&unknown.bytes);
        // A change without its value.
        let mut truncated = Writer::new();
        truncated.u64(3);
        truncated.u32(1);
        truncated.u32(0);
        host.receive_state(&truncated.bytes);
        host.receive_state(&[]);
        assert_eq!(engine_value(0), Value::Int(1));
    }

    #[test]
    fn status_reads_success_or_failure() {
        let mut ok = Writer::new();
        ok.u8(0);
        ok.u32(42);
        let mut reader = status(&ok.bytes).expect("success");
        assert_eq!(reader.u32().ok(), Some(42));
        let mut failed = Writer::new();
        failed.u8(1);
        failed.text("not_found");
        failed.text("No such window");
        assert_eq!(
            status(&failed.bytes).err(),
            Some(Failure::new("not_found", "No such window"))
        );
        // A failure without its code and message, and no status at all.
        assert_eq!(status(&[1]).err(), Some(Failure::new("ui_failed", "")));
        assert_eq!(
            status(&[]).err().map(|failure| failure.code),
            Some("invalid_reply".to_string())
        );
    }

    #[test]
    fn replies_complete_their_command_once() {
        let host = start(app());
        let results = Rc::new(RefCell::new(Vec::new()));
        let token = || {
            let results = Rc::clone(&results);
            host.token(
                None,
                Some(Box::new(move |result| results.borrow_mut().push(result))),
            )
        };
        let (first, second, third) = (token(), token(), token());
        assert!(first != second && second != third);
        let mut ok = Writer::new();
        ok.u8(0);
        ok.u64(7);
        let mut failed = Writer::new();
        failed.u8(1);
        failed.u64(7);
        failed.text("busy");
        failed.text("Try again later");
        host.receive_reply(first, &ok.bytes);
        host.receive_reply(first, &failed.bytes);
        host.receive_reply(second, &failed.bytes);
        host.receive_reply(third, &[0]);
        host.receive_reply(third + 1, &ok.bytes);
        assert_eq!(
            *results.borrow(),
            vec![
                Ok(()),
                Err(Failure::new("busy", "Try again later")),
                Err(Failure::new("invalid_reply", "malformed reply")),
            ]
        );
    }

    #[test]
    fn brand_color_becomes_the_accent() {
        let css = brand_css(53, 132, 228);
        assert!(css.contains("@define-color accent_bg_color rgb(53,132,228);\n"));
        assert!(css.contains("@define-color accent_color rgb(53,132,228);\n"));
    }

    #[test]
    fn prefer_gl_renderer_decision_matrix() {
        // GTK 4.14 must stay untouched (avoid downgrading ngl to legacy gl).
        assert!(!should_prefer_gl_renderer(
            (4, 14),
            None,
            Some("wayland-0"),
            None,
            false,
            true,
        ));
        assert!(!should_prefer_gl_renderer(
            (4, 15),
            None,
            Some("wayland-0"),
            None,
            false,
            true,
        ));
        // GTK 4.16 and 4.18 activate on Wayland with a hardware GPU.
        assert!(should_prefer_gl_renderer(
            (4, 16),
            None,
            Some("wayland-0"),
            None,
            false,
            true,
        ));
        assert!(should_prefer_gl_renderer(
            (4, 18),
            None,
            Some("wayland-0"),
            None,
            false,
            true,
        ));
        // Explicit non-empty GSK_RENDERER always wins; empty/whitespace counts as unset.
        assert!(!should_prefer_gl_renderer(
            (4, 16),
            Some("vulkan"),
            Some("wayland-0"),
            None,
            false,
            true,
        ));
        assert!(should_prefer_gl_renderer(
            (4, 16),
            Some(""),
            Some("wayland-0"),
            None,
            false,
            true,
        ));
        assert!(should_prefer_gl_renderer(
            (4, 16),
            Some("   "),
            Some("wayland-0"),
            None,
            false,
            true,
        ));
        // Wayland display must be present and non-empty.
        assert!(!should_prefer_gl_renderer(
            (4, 16),
            None,
            None,
            None,
            false,
            true,
        ));
        assert!(!should_prefer_gl_renderer(
            (4, 16),
            None,
            Some(""),
            None,
            false,
            true,
        ));
        // GDK_BACKEND must allow wayland when explicitly set.
        assert!(!should_prefer_gl_renderer(
            (4, 16),
            None,
            Some("wayland-0"),
            Some("x11"),
            false,
            true,
        ));
        assert!(!should_prefer_gl_renderer(
            (4, 16),
            None,
            Some("wayland-0"),
            Some("broadway"),
            false,
            true,
        ));
        assert!(should_prefer_gl_renderer(
            (4, 16),
            None,
            Some("wayland-0"),
            Some("wayland,x11"),
            false,
            true,
        ));
        assert!(should_prefer_gl_renderer(
            (4, 16),
            None,
            Some("wayland-0"),
            Some("x11, wayland"),
            false,
            true,
        ));
        assert!(should_prefer_gl_renderer(
            (4, 16),
            None,
            Some("wayland-0"),
            Some("*"),
            false,
            true,
        ));
        assert!(should_prefer_gl_renderer(
            (4, 16),
            None,
            Some("wayland-0"),
            Some(""),
            false,
            true,
        ));
        // Forced software GL or missing hardware GPU skips GL preference.
        assert!(!should_prefer_gl_renderer(
            (4, 16),
            None,
            Some("wayland-0"),
            None,
            true,
            true,
        ));
        assert!(!should_prefer_gl_renderer(
            (4, 16),
            None,
            Some("wayland-0"),
            None,
            false,
            false,
        ));
    }

    #[test]
    fn software_gl_env_detection() {
        assert!(!software_gl_forced_from_env(None, None, None));
        assert!(!software_gl_forced_from_env(
            Some("0"),
            Some("iris"),
            Some("opengl,vulkan")
        ));
        assert!(software_gl_forced_from_env(Some("1"), None, None));
        assert!(software_gl_forced_from_env(Some("true"), None, None));
        assert!(software_gl_forced_from_env(Some("YES"), None, None));
        assert!(software_gl_forced_from_env(None, Some("llvmpipe"), None));
        assert!(software_gl_forced_from_env(None, Some("softpipe"), None));
        assert!(software_gl_forced_from_env(None, Some("swrast"), None));
        assert!(software_gl_forced_from_env(None, None, Some("gl-software")));
        assert!(software_gl_forced_from_env(
            None,
            None,
            Some("opengl:gl-software,misc")
        ));
    }

    #[test]
    fn vgem_driver_detection() {
        assert!(drm_driver_is_vgem(Some("vgem"), None));
        assert!(drm_driver_is_vgem(Some("VGEM"), None));
        assert!(drm_driver_is_vgem(
            None,
            Some("DEVTYPE=drm_minor\nDRIVER=vgem\n")
        ));
        assert!(!drm_driver_is_vgem(Some("i915"), Some("DRIVER=i915\n")));
        assert!(!drm_driver_is_vgem(Some("amdgpu"), Some("DRIVER=amdgpu\n")));
        assert!(!drm_driver_is_vgem(None, None));
    }
}
