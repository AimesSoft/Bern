//! C++ generation from the IR for Qt 6 / QML on Linux.
//!
//! Three sources come out:
//! - `app_id.h`: bundle id, app id, and feature toggles needed at startup.
//! - `app_catalog.cpp`: strings, types, commands, sessions, and icon lookup
//!   tables (`IconThemeName` and `IconPath`).
//! - `app_ui.inl` + `app_ui.cpp`: every component and window built from the
//!   Qt 6 runtime's `B::` primitives inside `namespace bern::qt`.
//!
//! Expressions become C++ expressions over schema values evaluated in a
//! context `c`; locals (component parameters, row variables, pattern
//! bindings) live in the context, so every lambda captures nothing, and
//! each binding re-runs only when a cell it read changes.

mod catalog;
pub use interface::UI_SHARD_THRESHOLD;
mod content;
mod controls;
mod interface;
mod layout;
mod native;
mod navigation;
mod nodes;
mod styles;
mod table;

use bern_ir::{
    Action, Application, BinaryOp, Binding, Element, Expr, ExprKind, FieldRef, MediaOp, Prop,
    SessionOp, Text, WindowOp,
};
use bern_protocol::{Type, TypeTable, Value};

/// Indented line writer.
#[derive(Default)]
struct Out {
    lines: Vec<String>,
    indent: usize,
}

impl Out {
    fn line(&mut self, text: impl AsRef<str>) {
        let text = text.as_ref();
        if text.is_empty() {
            self.lines.push(String::new());
        } else {
            self.lines
                .push(format!("{}{}", "    ".repeat(self.indent), text));
        }
    }

    fn open(&mut self, text: impl AsRef<str>) {
        self.line(text);
        self.indent += 1;
    }

    fn close(&mut self, text: impl AsRef<str>) {
        self.indent = self.indent.saturating_sub(1);
        self.line(text);
    }

    fn finish(self) -> String {
        let mut text = self.lines.join("\n");
        text.push('\n');
        text
    }
}

fn escape(value: &str, out: &mut String) {
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            // Three octal digits: an escape never runs into the next
            // character.
            c if (c as u32) < 0x20 || c == '\u{7f}' => out.push_str(&format!("\\{:03o}", c as u32)),
            c => out.push(c),
        }
    }
}

/// A UTF-8 C++ string literal.
pub fn string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    escape(value, &mut out);
    out.push('"');
    out
}

/// A Qt `QStringLiteral("...")` expression.
pub fn qstring(value: &str) -> String {
    format!("QStringLiteral({})", string(value))
}

/// A `std::string` with the text, NUL characters included.
fn std_string(value: &str) -> String {
    if value.contains('\0') {
        format!("std::string({}, {})", string(value), value.len())
    } else {
        string(value)
    }
}

fn float(value: f64) -> String {
    if value.is_nan() {
        return "std::numeric_limits<double>::quiet_NaN()".into();
    }
    if value.is_infinite() {
        return if value > 0.0 {
            "std::numeric_limits<double>::infinity()".into()
        } else {
            "-std::numeric_limits<double>::infinity()".into()
        };
    }
    let text = format!("{value:?}");
    if text.contains('.') || text.contains('e') {
        text
    } else {
        format!("{text}.0")
    }
}

fn int(value: i64) -> String {
    if value == i64::MIN {
        "(-9223372036854775807LL - 1)".into()
    } else {
        format!("{value}LL")
    }
}

fn null(value: Option<String>) -> String {
    value.unwrap_or_else(|| "nullptr".into())
}

/// Designated initializers in declaration order, leaving out what is not
/// given.
fn designated(fields: &[(&str, Option<String>)]) -> String {
    let given: Vec<String> = fields
        .iter()
        .filter_map(|(name, value)| value.as_ref().map(|value| format!(".{name} = {value}")))
        .collect();
    format!("{{{}}}", given.join(", "))
}

/// A schema value as a C++ expression.
fn literal(value: &Value) -> String {
    let list = |values: &[Value]| values.iter().map(literal).collect::<Vec<_>>().join(", ");
    match value {
        Value::Unit => "Value::Unit()".into(),
        Value::Bool(value) => format!("Value::Bool({value})"),
        Value::Int(value) => format!("Value::Int({})", int(*value)),
        Value::Float(value) => format!("Value::Float({})", float(*value)),
        Value::Text(value) => format!("Value::Text({})", std_string(value)),
        Value::Enum { variant, fields } if fields.is_empty() => format!("Value::Enum({variant}u)"),
        Value::Enum { variant, fields } => format!("Value::Enum({variant}u, {{{}}})", list(fields)),
        Value::Optional(None) => "Value::None()".into(),
        Value::Optional(Some(value)) => format!("Value::Some({})", literal(value)),
        Value::Record(values) => format!("Value::Record({{{}}})", list(values)),
        Value::List(values) => format!("Value::List({{{}}})", list(values)),
    }
}

/// A children builder's opening.
const BUILDER: &str = "[](Parent const& p, Ctx const& c) {";

/// The platform `style!` rules and exemptions name for this target.
pub const PLATFORM: &str = "linux";

/// A C++ identifier for a name from `style!`: letters, digits and `_`.
fn ident(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

fn motion_ref(name: &str) -> String {
    format!("&M_{}", ident(name))
}

pub struct Generator<'a> {
    app: &'a Application,
    /// Optional project directory for reading co-located `NativeView` files.
    project_dir: Option<&'a std::path::Path>,
    /// Name of the component or window currently being emitted.
    current_scope: std::cell::RefCell<String>,
    /// Whether the nodes being written are the items of a sidebar.
    in_sidebar: std::cell::Cell<bool>,
    /// Whether the nodes being written sit inside a navigation shell
    /// (`SplitView` / `Tabs`) or a detached overlay (`Modal` / `BottomSheet` /
    /// popover), where a nested `Stack` must not take over the window title bar.
    in_shell: std::cell::Cell<bool>,
    /// Selection field of the enclosing `SplitView`'s `Sidebar` while emitting
    /// its top-level `Detail` routing shell (direct `Detail` children and pure
    /// unconstrained `Stack` wrappers), enabling LRU keep-alive only on a
    /// `match` that switches on that sidebar selection.
    split_detail_selection: std::cell::RefCell<Option<FieldRef>>,
    /// The application's own `.svg` icons as path data in a 20-unit square,
    /// by name; see [`bern_target_api::app_icon`].
    app_icons: Vec<(String, String)>,
    /// Whether the generated application enables Qt WebEngine (`WebPage`).
    has_webengine: bool,
}

impl<'a> Generator<'a> {
    pub fn new(app: &'a Application) -> Self {
        Self {
            app,
            project_dir: None,
            current_scope: std::cell::RefCell::new(String::new()),
            in_sidebar: std::cell::Cell::new(false),
            in_shell: std::cell::Cell::new(false),
            split_detail_selection: std::cell::RefCell::new(None),
            app_icons: Vec::new(),
            has_webengine: bern_target_api::svg::webpage_used(app),
        }
    }

    /// The outlines of the application's own icons, for the icon catalog.
    pub fn with_app_icons(mut self, icons: Vec<(String, String)>) -> Self {
        self.app_icons = icons;
        self
    }

    /// Override whether `BERN_HAS_WEBENGINE` is set to 1 in `app_id.h`.
    pub fn with_webengine(mut self, enabled: bool) -> Self {
        self.has_webengine = enabled;
        self
    }

    pub fn with_project_dir(app: &'a Application, project_dir: &'a std::path::Path) -> Self {
        Self {
            app,
            project_dir: Some(project_dir),
            current_scope: std::cell::RefCell::new(String::new()),
            in_sidebar: std::cell::Cell::new(false),
            in_shell: std::cell::Cell::new(false),
            split_detail_selection: std::cell::RefCell::new(None),
            app_icons: Vec::new(),
            has_webengine: bern_target_api::svg::webpage_used(app),
        }
    }

    pub(super) fn in_shell<R>(&self, body: impl FnOnce() -> R) -> R {
        let previous = self.in_shell.replace(true);
        let result = body();
        self.in_shell.set(previous);
        result
    }

    fn types(&self) -> &TypeTable {
        &self.app.types
    }

    fn session_index(&self, name: &str) -> usize {
        self.app
            .sessions
            .iter()
            .position(|session| session.name == name)
            .expect("session")
    }

    fn path(expr: String, path: &[usize]) -> String {
        if path.is_empty() {
            expr
        } else {
            let indices: Vec<String> = path.iter().map(|index| index.to_string()).collect();
            format!("R::At({expr}, {{{}}})", indices.join(", "))
        }
    }

    fn binding(&self, binding: &Binding) -> String {
        match binding {
            Binding::Engine { field, path } => Self::path(format!("c.Engine({field})"), path),
            Binding::Session {
                session,
                field,
                path,
            } => Self::path(
                format!("c.Session({}, {field})", self.session_index(session)),
                path,
            ),
            Binding::Local { name, path, .. } => {
                Self::path(format!("c.Local({})", string(name)), path)
            }
            // No foldable runs this desktop target.
            Binding::Window { field } if field == "fold" => literal(&Value::Float(0.0)),
            // `window.idle`, `window.key` and the window's size, `window.compact` ...
            Binding::Window { field } => format!("c.WindowFlag({})", string(field)),
            Binding::Player { player, field } => {
                format!("c.Player({}, {})", string(player), string(field))
            }
        }
    }

    fn expr(&self, expr: &Expr) -> String {
        match &expr.kind {
            ExprKind::Literal { value } => literal(value),
            // A named corner a build for a platform has not resolved:
            // its radius on every platform.
            ExprKind::Corner { radius, .. } => literal(&Value::Float(*radius)),
            ExprKind::Binding { binding } => self.binding(binding),
            ExprKind::Variant { variant, fields } => {
                let values = std::iter::once(format!("{variant}u"))
                    .chain(fields.iter().map(|field| self.expr(field)))
                    .collect::<Vec<_>>();
                format!("R::Variant({})", values.join(", "))
            }
            ExprKind::If {
                cond,
                then,
                otherwise,
            } => format!(
                "({} ? ({}) : ({}))",
                self.condition(cond),
                self.expr(then),
                self.expr(otherwise)
            ),
            ExprKind::Not { expr } => format!("R::Not({})", self.expr(expr)),
            ExprKind::Neg { expr } => format!("R::Neg({})", self.expr(expr)),
            ExprKind::Binary { op, lhs, rhs } => {
                let (left, right) = (self.expr(lhs), self.expr(rhs));
                match op {
                    BinaryOp::And => format!("R::And({left}, [&] {{ return {right}; }})"),
                    BinaryOp::Or => format!("R::Or({left}, [&] {{ return {right}; }})"),
                    other => {
                        let name = match other {
                            BinaryOp::Eq => "Eq",
                            BinaryOp::Ne => "Ne",
                            BinaryOp::Lt => "Lt",
                            BinaryOp::Le => "Le",
                            BinaryOp::Gt => "Gt",
                            _ => "Ge",
                        };
                        format!("R::{name}({left}, {right})")
                    }
                }
            }
        }
    }

    fn condition(&self, expr: &Expr) -> String {
        format!("R::Truthy({})", self.expr(expr))
    }

    /// Display text of a value, by type.
    fn display(&self, expr: &Expr) -> String {
        let value = self.expr(expr);
        match &expr.ty {
            Type::Enum { name } => format!("bern::Text::Display({value}, {})", string(name)),
            _ => format!("R::Plain({value})"),
        }
    }

    /// A `bern::Text::Arg` for a `tr!` argument: dates stay dates for their
    /// patterns, numbers keep their value for plural branches, enums show
    /// their labels.
    fn argument(&self, expr: &Expr) -> String {
        let value = self.expr(expr);
        match &expr.ty {
            Type::Enum { name } => format!(
                "bern::Text::Arg(bern::Text::Display({value}, {}))",
                string(name)
            ),
            Type::Record { name } if name == bern_protocol::format::CALENDAR_DATE => {
                format!("bern::Text::DateArg({value})")
            }
            _ => format!("bern::Text::ArgOf({value})"),
        }
    }

    fn text(&self, text: &Text) -> String {
        match text {
            Text::Localized { text, args } => {
                if text.params.is_empty() {
                    format!("bern::Text::Tr({})", string(&text.key))
                } else {
                    let values: Vec<_> = text
                        .params
                        .iter()
                        .map(|param| {
                            let value = args
                                .iter()
                                .find(|(name, _)| name == param)
                                .map(|(_, expr)| self.argument(expr))
                                .unwrap_or_else(|| "bern::Text::Arg()".into());
                            format!("{{{}, {value}}}", string(param))
                        })
                        .collect();
                    format!(
                        "bern::Text::Fmt({}, {{{}}})",
                        string(&text.key),
                        values.join(", ")
                    )
                }
            }
            Text::Dynamic { expr } => self.display(expr),
        }
    }

    fn text_getter(&self, text: &Text) -> String {
        format!("[](Ctx const& c) {{ return {}; }}", self.text(text))
    }

    fn text_prop(&self, element: &Element, name: &str) -> Option<String> {
        element.text(name).map(|text| self.text_getter(text))
    }

    fn getter(&self, expr: &Expr) -> String {
        format!("[](Ctx const& c) {{ return {}; }}", self.expr(expr))
    }

    fn id(&self, element: &Element) -> String {
        string(element.id.as_deref().unwrap_or(&element.path))
    }

    fn optional_id(&self, element: &Element) -> String {
        null(element.id.as_ref().map(|_| self.id(element)))
    }

    fn field_ref(&self, field: &FieldRef) -> String {
        format!(
            "Field{{{}, {}}}",
            self.session_index(&field.session),
            field.field
        )
    }

    fn field(&self, element: &Element, name: &str) -> Option<String> {
        element.field(name).map(|field| self.field_ref(field))
    }

    fn values(&self, args: &[Expr]) -> String {
        let values: Vec<_> = args.iter().map(|arg| self.expr(arg)).collect();
        format!("Values{{{}}}", values.join(", "))
    }

    fn action_body(&self, action: &Action) -> String {
        match action {
            Action::Session { field, op } => {
                let target = self.field_ref(field);
                match op {
                    SessionOp::Set { value } => {
                        format!("c.Write({target}, {})", self.expr(value))
                    }
                    SessionOp::Toggle => {
                        format!("c.Write({target}, R::Not(c.Peek({target})))")
                    }
                    SessionOp::PushStr { value } => format!(
                        "c.Write({target}, R::Append(c.Peek({target}), {}))",
                        self.expr(value)
                    ),
                    SessionOp::Pop => format!("c.Write({target}, R::DropLast(c.Peek({target})))"),
                    SessionOp::Add { delta } => format!(
                        "c.Write({target}, R::AddInt(c.Peek({target}), {}))",
                        self.expr(delta)
                    ),
                }
            }
            Action::Engine { command, args } => {
                format!("Dispatch(c, {command}, {})", self.values(args))
            }
            Action::Window { op, window, key } => {
                let target = string(window);
                match key {
                    None => match op {
                        WindowOp::Open | WindowOp::Activate => {
                            format!("WindowOps::Open(c, {target})")
                        }
                        WindowOp::ToggleFullscreen => {
                            format!("WindowOps::ToggleFullscreen(c, {target})")
                        }
                        WindowOp::Close => format!("WindowOps::Close(c, {target})"),
                    },
                    Some(key_expr) => {
                        let key_arg = format!("R::AsText({})", self.expr(key_expr));
                        match op {
                            WindowOp::Open => format!("WindowOps::Open(c, {target}, {key_arg})"),
                            WindowOp::Activate => {
                                format!("WindowOps::Activate(c, {target}, {key_arg})")
                            }
                            WindowOp::ToggleFullscreen => {
                                format!("WindowOps::ToggleFullscreen(c, {target}, {key_arg})")
                            }
                            WindowOp::Close => format!("WindowOps::Close(c, {target}, {key_arg})"),
                        }
                    }
                }
            }
            Action::Media { player, op, args } => {
                let values: Vec<_> = args.iter().map(|arg| self.expr(arg)).collect();
                let player = string(player);
                match op {
                    MediaOp::Open => format!(
                        "MediaOps::Open(c, {player}, {})",
                        values
                            .first()
                            .cloned()
                            .unwrap_or_else(|| "Value::Unit()".into())
                    ),
                    other => {
                        let name = match other {
                            MediaOp::Play => "Play",
                            MediaOp::Pause => "Pause",
                            MediaOp::Seek => "Seek",
                            MediaOp::SetVolume => "SetVolume",
                            _ => "SetMuted",
                        };
                        format!(
                            "MediaOps::Send(c, MediaOp::{name}, {player}, Values{{{}}})",
                            values.join(", ")
                        )
                    }
                }
            }
        }
    }

    fn action(&self, element: &Element) -> Option<String> {
        element
            .action
            .as_ref()
            .map(|action| match element.clearing() {
                // The draft empties after the action.
                Some(clear) => format!(
                    "[](Ctx const& c) {{ {}; {}; }}",
                    self.action_body(action),
                    self.action_body(&clear)
                ),
                None => format!("[](Ctx const& c) {{ {}; }}", self.action_body(action)),
            })
    }

    fn keyword(element: &Element, name: &str) -> Option<String> {
        element.keyword(name).map(string)
    }

    fn icon(element: &Element, name: &str) -> Option<String> {
        element.icon(name).map(string)
    }

    fn number(element: &Element, name: &str) -> Option<String> {
        element.number(name).map(float)
    }

    fn enabled(&self, element: &Element) -> Option<String> {
        element.expr("enabled").map(|expr| self.getter(expr))
    }

    /// A length: a number, or an expression the length follows.
    fn len(&self, element: &Element, name: &str) -> Option<String> {
        match element.prop(name)? {
            Prop::Number { value } => Some(format!("B::Len({})", float(*value))),
            Prop::Expr { expr } => Some(format!("B::Len(Get({}))", self.getter(expr))),
            _ => None,
        }
    }

    /// `shape: capsule` and `height` of a system control.
    fn shape(&self, element: &Element) -> Option<String> {
        let capsule = element.keyword("shape") == Some("capsule");
        let height = self.len(element, "height");
        (capsule || height.is_some()).then(|| {
            designated(&[
                ("capsule", capsule.then(|| "true".to_string())),
                ("height", height),
            ])
            .replacen('{', "B::ControlShape{", 1)
        })
    }

    /// What a control shows and how it changes, as designated fields: the
    /// value `controlled` reads (`checked`, `selected`, `current`), which a
    /// change sets by running the action's command with the new value `v`
    /// in place of that value; or its draft field, after which its action
    /// runs.
    fn model(&self, element: &Element, controlled: &str) -> Vec<(&'static str, Option<String>)> {
        if let Some(expr) = element.expr(controlled) {
            let change = match element.action.as_ref() {
                Some(Action::Engine { command, args }) => {
                    let values: Vec<_> = args
                        .iter()
                        .map(|arg| {
                            if arg == expr {
                                match arg.ty {
                                    Type::Int => {
                                        "Value::Int(std::llround(R::AsDouble(v)))".to_string()
                                    }
                                    Type::Float => "Value::Float(R::AsDouble(v))".to_string(),
                                    _ => "v".to_string(),
                                }
                            } else {
                                self.expr(arg)
                            }
                        })
                        .collect();
                    format!(
                        "[](Ctx const& c, Value const& v) {{ Dispatch(c, {command}, Values{{{}}}); }}",
                        values.join(", ")
                    )
                }
                Some(Action::Session {
                    field,
                    op: bern_ir::SessionOp::Set { value },
                }) if value == expr => {
                    let rhs = match field.ty {
                        Type::Int => "Value::Int(std::llround(R::AsDouble(v)))",
                        Type::Float => "Value::Float(R::AsDouble(v))",
                        _ => "v",
                    };
                    let target = self.field_ref(field);
                    format!("[](Ctx const& c, Value const& v) {{ c.Write({target}, {rhs}); }}")
                }
                Some(other) => format!(
                    "[](Ctx const& c, Value const&) {{ {}; }}",
                    self.action_body(other)
                ),
                None => "nullptr".into(),
            };
            return vec![
                ("current", Some(self.getter(expr))),
                ("change", Some(change)),
            ];
        }
        vec![
            ("field", self.field(element, "value")),
            ("then", self.action(element)),
        ]
    }

    /// `animate`'s spring, for the bound lengths of an element.
    fn animate(element: &Element) -> Option<String> {
        element.keyword("animate").map(motion_ref)
    }

    fn reflow(element: &Element) -> Option<String> {
        element.keyword("reflow").map(motion_ref)
    }

    /// The style an element of `kind` (and `variant`) uses, `&S_name`.
    fn style(&self, kind: &str, variant: Option<&str>) -> Option<String> {
        bern_target_api::style::resolve(self.app, PLATFORM, kind, variant)
            .map(|style| format!("&S_{}", style.name))
    }

    /// The kinds of file `pick:` / `save:` asks for, or a drop area takes.
    fn files(element: &Element) -> Option<String> {
        element.keyword("files").map(string).or_else(|| {
            (element.field("pick").is_some() || element.field("save").is_some())
                .then(|| string("any"))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_escape_for_cpp_and_qt() {
        assert_eq!(string("a\"b\\c\n"), "\"a\\\"b\\\\c\\n\"");
        assert_eq!(string("中文"), "\"中文\"");
        assert_eq!(string("\u{1}2"), "\"\\0012\"");
        assert_eq!(qstring("中文"), "QStringLiteral(\"中文\")");
    }

    #[test]
    fn floats_are_double_literals() {
        assert_eq!(float(1.0), "1.0");
        assert_eq!(float(0.25), "0.25");
        assert_eq!(
            float(f64::INFINITY),
            "std::numeric_limits<double>::infinity()"
        );
    }

    #[test]
    fn literals_build_values() {
        let value = Value::Enum {
            variant: 2,
            fields: vec![Value::Text("x".into()), Value::Optional(None)],
        };
        assert_eq!(
            literal(&value),
            "Value::Enum(2u, {Value::Text(\"x\"), Value::None()})"
        );
        assert_eq!(literal(&Value::List(vec![])), "Value::List({})");
        assert_eq!(
            literal(&Value::Int(i64::MIN)),
            "Value::Int((-9223372036854775807LL - 1))"
        );
    }

    #[test]
    fn tooltip_runtime_supports_detail_and_window_positioning() {
        let runtime = |name: &str| {
            crate::RUNTIME
                .iter()
                .find_map(|(file, contents)| (*file == name).then_some(*contents))
                .unwrap_or_else(|| panic!("missing runtime file {name}"))
        };
        let controls = runtime("bern_qt_controls.cpp");
        assert!(controls.contains("props.detail ? props.detail(c) : QString()"));
        assert!(controls.contains("ShowBernTooltip(weakTip, weakWrap, text, detail, keys"));
        assert!(controls.contains("QMetaObject::invokeMethod(tip, \"present\")"));
        assert!(controls.contains("QMetaObject::invokeMethod(tip, \"hideNow\")"));
        let qml = crate::QML
            .iter()
            .find_map(|(file, contents)| (*file == "Bern/BernToolTip.qml").then_some(*contents))
            .expect("missing BernToolTip.qml");
        assert!(qml.contains("Popup {"));
        assert!(qml.contains("property string detailText"));
        assert!(qml.contains("property real showDelay"));
        assert!(qml.contains("function positionAtAnchor()"));
        assert!(qml.contains("anchorItem.mapToItem(parent, 0, 0)"));
        assert!(!qml.contains("QtQuick.Controls.ToolTip"));
    }

    #[test]
    fn designated_initializers_skip_missing_fields() {
        assert_eq!(
            designated(&[
                ("id", Some("\"a\"".into())),
                ("label", None),
                ("icon", Some("\"x\"".into()))
            ]),
            "{.id = \"a\", .icon = \"x\"}"
        );
        assert_eq!(designated(&[("id", None)]), "{}");
    }
}
