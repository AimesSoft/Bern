//! Code generation for `NativeView` elements in Qt 6 QML on Linux.
//!
//! Supports both `.qt.cpp` and `.qt.qml` native views:
//! - `.cpp`: generates `namespace native_<symbol>` with typed `Theme` (`QColor` + `bool`), `Props`, and `Actions` structs, includes `native/<symbol>.cpp`, calls `QQuickItem* _el = native_<symbol>::build(_props, _actions, _theme);`, and mounts it via `B::MountNativeView(p, c, _el, "<id>");`.
//! - `.qml`: populates `B::QmlNativeHost` with all reactive values, texts, drafts, actions, numbers, bools, inputs, and theme accessors, loads `qrc:/bern/native/<symbol>.qml`, and mounts via `B::MountQmlNativeView`.
//!
//! All declared Bern entries (`NativeAction`, `NativeNumber`, `NativeBool`,
//! `NativeInput`) are registered in `Controls::Register` automatically so the
//! CLI works identically for both C++ and QML native views.

use super::{Generator, Out, float, qstring, std_string, string};
use bern_ir::native::{
    CollectedNativeView, NativeEntryInfo, NativeEntryKind, NativeViewInfo, collect_native_views,
    find_native_source, inspect_native_view, snake_ident,
};
use bern_ir::{Action, Element, Expr};
use bern_protocol::Type;
use std::path::Path;

fn is_qml(path: &str) -> bool {
    path.ends_with(".qml")
}

fn sanitize_rel_path(raw: &str) -> String {
    Path::new(raw)
        .components()
        .filter_map(|c| match c {
            std::path::Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn native_entry_filename(path: &str, fallback: &str) -> String {
    Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| fallback.into())
}

fn cpp_type(ty: &Type) -> &'static str {
    match ty {
        Type::Bool => "bool",
        Type::Int => "int64_t",
        Type::Float => "double",
        Type::Text => "QString",
        Type::Optional { inner } => match inner.as_ref() {
            Type::Int => "std::optional<int64_t>",
            Type::Float => "std::optional<double>",
            Type::Text => "std::optional<QString>",
            _ => "std::optional<double>",
        },
        Type::List { inner } => match inner.as_ref() {
            Type::Bool => "std::vector<bool>",
            Type::Int => "std::vector<int64_t>",
            Type::Text => "std::vector<QString>",
            _ => "std::vector<double>",
        },
        _ => "double",
    }
}

fn unpack_cpp(expr_val: &str, ty: &Type) -> String {
    match ty {
        Type::Bool => format!("R::Truthy({expr_val})"),
        Type::Int => format!("static_cast<int64_t>(std::llround(R::AsDouble({expr_val})))"),
        Type::Float => format!("R::AsDouble({expr_val})"),
        Type::Text => format!("R::Plain({expr_val})"),
        Type::Optional { inner } => {
            let some = match inner.as_ref() {
                Type::Int => "static_cast<int64_t>(std::llround(R::AsDouble(*opt)))",
                Type::Float => "R::AsDouble(*opt)",
                Type::Text => "R::Plain(*opt)",
                _ => "R::AsDouble(*opt)",
            };
            format!(
                "[&]() -> {} {{ auto opt = R::Some({expr_val}); return opt ? std::optional{{{some}}} : std::nullopt; }}()",
                cpp_type(ty)
            )
        }
        Type::List { inner } => {
            let item = match inner.as_ref() {
                Type::Bool => "R::Truthy(item)",
                Type::Int => "static_cast<int64_t>(std::llround(R::AsDouble(item)))",
                Type::Text => "R::Plain(item)",
                _ => "R::AsDouble(item)",
            };
            format!(
                "[&]() -> {} {{ {} out; for (auto const& item : R::AsList({expr_val})) out.push_back({item}); return out; }}()",
                cpp_type(ty),
                cpp_type(ty)
            )
        }
        _ => format!("R::AsDouble({expr_val})"),
    }
}

fn pack_cpp(var: &str, ty: &Type) -> String {
    match ty {
        Type::Bool => format!("Value::Bool({var})"),
        Type::Int => format!("Value::Int({var})"),
        Type::Float => format!("Value::Float({var})"),
        Type::Text => format!("Value::Text(bern::Utf8({var}))"),
        Type::Optional { inner } => match inner.as_ref() {
            Type::Float => format!("({var} ? Value::Some(Value::Float(*{var})) : Value::None())"),
            Type::Int => format!("({var} ? Value::Some(Value::Int(*{var})) : Value::None())"),
            Type::Text => {
                format!("({var} ? Value::Some(Value::Text(bern::Utf8(*{var}))) : Value::None())")
            }
            _ => "Value::None()".into(),
        },
        _ => format!("Value::Float({var})"),
    }
}

impl Generator<'_> {
    fn read_native_source(&self, path: &str) -> String {
        self.project_dir
            .map(|dir| dir.join(path))
            .filter(|p| p.exists())
            .and_then(|p| std::fs::read_to_string(p).ok())
            .or_else(|| find_native_source(self.app, path).map(|def| def.source.clone()))
            .unwrap_or_default()
    }

    fn read_companion_source(&self, comp: &bern_ir::native::NativeCompanionFile) -> String {
        self.project_dir
            .map(|dir| dir.join(&comp.path))
            .filter(|p| p.exists())
            .and_then(|p| std::fs::read_to_string(p).ok())
            .unwrap_or_else(|| comp.source.clone())
    }

    fn native_entry_rel(&self, sym: &str, path: &str) -> String {
        let has_companions =
            find_native_source(self.app, path).is_some_and(|def| !def.companions.is_empty());
        if has_companions {
            let fallback = if is_qml(path) { "view.qml" } else { "view.cpp" };
            format!("native/{sym}/{}", native_entry_filename(path, fallback))
        } else if is_qml(path) {
            format!("native/{sym}.qml")
        } else {
            format!("native/{sym}.cpp")
        }
    }

    fn collect_native_with_companions(&self, want_qml: bool) -> Vec<(String, String)> {
        let mut emitted = std::collections::BTreeSet::new();
        let mut emitted_paths = std::collections::BTreeSet::new();
        let mut out = Vec::new();
        for view in collect_native_views(self.app) {
            let Some(path) = view.info.file_for("qt") else {
                continue;
            };
            if is_qml(path) != want_qml || !emitted.insert(view.symbol.clone()) {
                continue;
            }
            let entry_rel = self.native_entry_rel(&view.symbol, path);
            if emitted_paths.insert(entry_rel.to_ascii_lowercase()) {
                out.push((entry_rel, self.read_native_source(path)));
            }
            if let Some(def) = find_native_source(self.app, path) {
                for comp in &def.companions {
                    let clean = sanitize_rel_path(&comp.rel_path);
                    if clean.is_empty() {
                        continue;
                    }
                    let comp_rel = format!("native/{}/{clean}", view.symbol);
                    if emitted_paths.insert(comp_rel.to_ascii_lowercase()) {
                        out.push((comp_rel, self.read_companion_source(comp)));
                    }
                }
            }
        }
        out
    }

    /// Collect all `.cpp` native views (and their multi-file companions) for `qt`
    /// as `(relative_path, contents)`.
    pub fn native_cpp_files(&self) -> Vec<(String, String)> {
        self.collect_native_with_companions(false)
    }

    /// Collect all `.qml` native views (and their multi-file companions) for `qt`
    /// as `(relative_path, contents)`, for `app_native.qrc`.
    pub fn native_qml_files(&self) -> Vec<(String, String)> {
        self.collect_native_with_companions(true)
    }

    /// Emit per-view `namespace native_<symbol>` definitions for ejected builds
    /// (`../native/<symbol>.cpp` or `../native/<symbol>/<entry>`), returning
    /// both the wrapper header and copied files (including companions).
    pub(super) fn native_view_namespaces_split(&self) -> (String, Vec<(String, String)>) {
        let views: Vec<CollectedNativeView<'_>> = collect_native_views(self.app)
            .into_iter()
            .filter(|v| v.info.file_for("qt").is_some_and(|p| !is_qml(p)))
            .collect();
        if views.is_empty() {
            return (String::new(), Vec::new());
        }
        let mut out = Out::default();
        out.line("// Co-located native UI views.");
        out.line("// Ejected from Bern — edit freely.");
        out.line("");
        let mut emitted = std::collections::BTreeSet::new();
        let mut emitted_paths = std::collections::BTreeSet::new();
        let mut native_files = Vec::new();
        for view in &views {
            if !emitted.insert(view.symbol.clone()) {
                continue;
            }
            let Some(path) = view.info.file_for("qt") else {
                continue;
            };
            let entry_rel = self.native_entry_rel(&view.symbol, path);
            if emitted_paths.insert(entry_rel.to_ascii_lowercase()) {
                native_files.push((entry_rel.clone(), self.read_native_source(path)));
            }
            if let Some(def) = find_native_source(self.app, path) {
                for comp in &def.companions {
                    let clean = sanitize_rel_path(&comp.rel_path);
                    if clean.is_empty() {
                        continue;
                    }
                    let comp_rel = format!("native/{}/{clean}", view.symbol);
                    if emitted_paths.insert(comp_rel.to_ascii_lowercase()) {
                        native_files.push((comp_rel, self.read_companion_source(comp)));
                    }
                }
            }
            out.open(format!("namespace native_{} {{", view.symbol));
            self.emit_native_types(&mut out, &view.info);
            out.line(format!("#include \"../{entry_rel}\""));
            out.line("inline QQuickItem* _bern_mount(Props const& p, Actions const& a, Theme const& t) { return build(p, a, t); }");
            out.close("}");
            out.line("");
        }
        (out.finish(), native_files)
    }

    /// Emit per-view `namespace native_<symbol>` definitions at the top of
    /// `app_ui.inl` for every `NativeView` providing a `.cpp` `qt` file.
    pub(super) fn native_view_namespaces(&self, out: &mut Out) {
        let views: Vec<CollectedNativeView<'_>> = collect_native_views(self.app)
            .into_iter()
            .filter(|v| v.info.file_for("qt").is_some_and(|p| !is_qml(p)))
            .collect();
        if views.is_empty() {
            return;
        }
        out.line("// Co-located native UI views.");
        let mut emitted = std::collections::BTreeSet::new();
        for view in &views {
            if !emitted.insert(view.symbol.clone()) {
                continue;
            }
            let Some(path) = view.info.file_for("qt") else {
                continue;
            };
            let entry_rel = self.native_entry_rel(&view.symbol, path);
            let has_companions =
                find_native_source(self.app, path).is_some_and(|def| !def.companions.is_empty());
            out.open(format!("namespace native_{} {{", view.symbol));
            self.emit_native_types(out, &view.info);
            if self.project_dir.is_some() || has_companions {
                out.line(format!("#include \"{entry_rel}\""));
            } else if let Some(def) = find_native_source(self.app, path) {
                for line in def.source.lines() {
                    out.line(line);
                }
            } else {
                out.line(format!("#include \"{entry_rel}\""));
            }
            out.line("inline QQuickItem* _bern_mount(Props const& p, Actions const& a, Theme const& t) { return build(p, a, t); }");
            out.close("}");
            out.line("");
        }
    }

    /// Emit header-only declarations of `namespace native_<symbol>` (`Theme`,
    /// `Props`, `Actions`, and `_bern_mount`) for sharded compilation units.
    pub(super) fn native_view_decls(&self, out: &mut Out) {
        let views: Vec<CollectedNativeView<'_>> = collect_native_views(self.app)
            .into_iter()
            .filter(|v| v.info.file_for("qt").is_some_and(|p| !is_qml(p)))
            .collect();
        if views.is_empty() {
            return;
        }
        out.line("// Co-located native UI view declarations.");
        let mut emitted = std::collections::BTreeSet::new();
        for view in &views {
            if !emitted.insert(view.symbol.clone()) {
                continue;
            }
            out.open(format!("namespace native_{} {{", view.symbol));
            self.emit_native_types(out, &view.info);
            out.line("QQuickItem* _bern_mount(Props const& p, Actions const& a, Theme const& t);");
            out.close("}");
            out.line("");
        }
    }

    /// Emit `app_ui_native.cpp` defining every C++ `NativeView` once in its
    /// own compilation unit when sharded UI generation is active.
    pub(super) fn native_view_defs(&self) -> Option<String> {
        let views: Vec<CollectedNativeView<'_>> = collect_native_views(self.app)
            .into_iter()
            .filter(|v| v.info.file_for("qt").is_some_and(|p| !is_qml(p)))
            .collect();
        if views.is_empty() {
            return None;
        }
        let mut out = Out::default();
        out.line("// Generated by Bern from co-located Qt native views. Do not edit.");
        out.line("#include \"app_ui_common.h\"");
        out.line("");
        out.open("namespace bern::qt {");
        let mut emitted = std::collections::BTreeSet::new();
        for view in &views {
            if !emitted.insert(view.symbol.clone()) {
                continue;
            }
            let Some(path) = view.info.file_for("qt") else {
                continue;
            };
            let entry_rel = self.native_entry_rel(&view.symbol, path);
            let has_companions =
                find_native_source(self.app, path).is_some_and(|def| !def.companions.is_empty());
            out.open(format!("namespace native_{} {{", view.symbol));
            if self.project_dir.is_some() || has_companions {
                out.line(format!("#include \"{entry_rel}\""));
            } else if let Some(def) = find_native_source(self.app, path) {
                for line in def.source.lines() {
                    out.line(line);
                }
            } else {
                out.line(format!("#include \"{entry_rel}\""));
            }
            out.line("QQuickItem* _bern_mount(Props const& p, Actions const& a, Theme const& t) { return build(p, a, t); }");
            out.close("}");
            out.line("");
        }
        out.close("}");
        Some(out.finish())
    }

    fn emit_native_types(&self, out: &mut Out, info: &NativeViewInfo<'_>) {
        out.open("struct Theme {");
        out.line("std::function<bool()> is_dark;");
        out.line("std::function<QColor(char const*)> role;");
        out.line("QColor accent() const { return role(\"accent\"); }");
        out.line("QColor surface() const { return role(\"surface.canvas\"); }");
        out.line("QColor text_primary() const { return role(\"text.primary\"); }");
        out.line("QColor text_secondary() const { return role(\"text.secondary\"); }");
        out.line("QColor border() const { return role(\"control.border\"); }");
        out.close("};");

        out.open("struct Props {");
        for val in &info.values {
            out.line(format!(
                "std::function<{}()> {};",
                cpp_type(&val.expr.ty),
                snake_ident(val.name)
            ));
        }
        for text in &info.texts {
            out.line(format!(
                "std::function<QString()> {};",
                snake_ident(text.name)
            ));
        }
        for draft in &info.drafts {
            out.line(format!(
                "std::function<{}()> {};",
                cpp_type(&draft.field.ty),
                snake_ident(draft.name)
            ));
        }
        for entry in &info.entries {
            let sid = snake_ident(entry.id);
            out.line(format!("std::function<QString()> {sid}_label;"));
            match entry.kind {
                NativeEntryKind::Action => {}
                NativeEntryKind::Number { min, max, step, .. } => {
                    out.line(format!("std::function<double()> {sid};"));
                    out.line(format!("double {sid}_min = {};", float(min)));
                    out.line(format!("double {sid}_max = {};", float(max)));
                    if let Some(step) = step {
                        out.line(format!("double {sid}_step = {};", float(step)));
                    }
                }
                NativeEntryKind::Bool { .. } => {
                    out.line(format!("std::function<bool()> {sid};"));
                }
                NativeEntryKind::Input { .. } => {
                    out.line(format!("std::function<QString()> {sid};"));
                }
            }
        }
        out.close("};");

        out.open("struct Actions {");
        for draft in &info.drafts {
            let name = snake_ident(draft.name);
            out.line(format!(
                "std::function<void({} const&)> set_{name};",
                cpp_type(&draft.field.ty)
            ));
        }
        for entry in &info.entries {
            let sid = snake_ident(entry.id);
            match entry.kind {
                NativeEntryKind::Action => {
                    out.line(format!("std::function<void()> {sid};"));
                }
                NativeEntryKind::Number { .. } => {
                    out.line(format!("std::function<void(double)> set_{sid};"));
                }
                NativeEntryKind::Bool { .. } => {
                    out.line(format!("std::function<void(bool)> set_{sid};"));
                }
                NativeEntryKind::Input { .. } => {
                    out.line(format!("std::function<void(QString const&)> set_{sid};"));
                }
            }
        }
        out.close("};");
    }

    pub(super) fn native_view(&self, out: &mut Out, element: &Element) {
        let Some(info) = inspect_native_view(element) else {
            return;
        };
        let Some(path) = info.file_for("qt") else {
            if let Some(fallback) = info.fallback {
                self.nodes(out, fallback);
            }
            return;
        };
        let scope = self.current_scope.borrow().clone();
        let sym = bern_ir::native::view_symbol(&scope, info.id);
        if is_qml(path) {
            self.native_view_qml(out, &info, &sym, path);
        } else {
            self.native_view_cpp(out, &info, &sym);
        }
    }

    fn native_view_cpp(&self, out: &mut Out, info: &NativeViewInfo<'_>, sym: &str) {
        let ns = format!("native_{sym}");
        out.open("{");
        out.line(format!("{ns}::Props _props;"));
        for val in &info.values {
            let field = snake_ident(val.name);
            let expr = self.expr(val.expr);
            let unpacked = unpack_cpp(&expr, &val.expr.ty);
            out.line(format!("_props.{field} = [c]() {{ return {unpacked}; }};"));
        }
        for text in &info.texts {
            let field = snake_ident(text.name);
            let txt = self.text(text.text);
            out.line(format!("_props.{field} = [c]() {{ return {txt}; }};"));
        }
        for draft in &info.drafts {
            let field = snake_ident(draft.name);
            let fref = self.field_ref(draft.field);
            let read = format!("c.Read({fref})");
            let unpacked = unpack_cpp(&read, &draft.field.ty);
            out.line(format!("_props.{field} = [c]() {{ return {unpacked}; }};"));
        }
        for entry in &info.entries {
            let sid = snake_ident(entry.id);
            let lbl = self.text(entry.label);
            out.line(format!("_props.{sid}_label = [c]() {{ return {lbl}; }};"));
            match entry.kind {
                NativeEntryKind::Action => {}
                NativeEntryKind::Number { current, .. } => {
                    let expr = self.expr(current);
                    out.line(format!(
                        "_props.{sid} = [c]() {{ return R::AsDouble({expr}); }};"
                    ));
                }
                NativeEntryKind::Bool { checked } => {
                    let expr = self.expr(checked);
                    out.line(format!(
                        "_props.{sid} = [c]() {{ return R::Truthy({expr}); }};"
                    ));
                }
                NativeEntryKind::Input { current } => {
                    let expr = self.expr(current);
                    out.line(format!(
                        "_props.{sid} = [c]() {{ return R::Plain({expr}); }};"
                    ));
                }
            }
        }

        out.line(format!("{ns}::Actions _actions;"));
        for draft in &info.drafts {
            let field = snake_ident(draft.name);
            let fref = self.field_ref(draft.field);
            let packed = pack_cpp("v", &draft.field.ty);
            out.line(format!(
                "_actions.set_{field} = [c]({} const& v) {{ c.Write({fref}, {packed}); }};",
                cpp_type(&draft.field.ty)
            ));
        }
        for entry in &info.entries {
            let sid = snake_ident(entry.id);
            match entry.kind {
                NativeEntryKind::Action => {
                    let body = self.action_body(entry.action);
                    out.line(format!("_actions.{sid} = [c]() {{ {body}; }};"));
                }
                NativeEntryKind::Number {
                    current, min, max, ..
                } => {
                    let body = self.native_controlled_body(entry.action, current, "clamped");
                    out.line(format!(
                        "_actions.set_{sid} = [c](double raw) {{ double clamped = (std::clamp)(raw, {}, {}); {body}; }};",
                        float(min),
                        float(max)
                    ));
                }
                NativeEntryKind::Bool { checked } => {
                    let body = self.native_controlled_body(entry.action, checked, "val");
                    out.line(format!("_actions.set_{sid} = [c](bool val) {{ {body}; }};"));
                }
                NativeEntryKind::Input { current } => {
                    let body = self.native_controlled_body(entry.action, current, "utf8");
                    out.line(format!(
                        "_actions.set_{sid} = [c](QString const& val) {{ std::string utf8 = bern::Utf8(val); {body}; }};"
                    ));
                }
            }
        }

        out.line(format!("{ns}::Theme _theme;"));
        out.line("_theme.is_dark = [c]() { B::themeTick.Get(); return B::IsDark(c.win); };");
        out.line("_theme.role = [c](char const* role) { B::themeTick.Get(); bool dark = B::IsDark(c.win); return B::ColorOf(c.win, dark, B::Paint(role)); };");

        let view_id = string(info.id);
        let view_label = self.text(info.label);
        out.line(format!(
            "QQuickItem* _el = {ns}::_bern_mount(_props, _actions, _theme);"
        ));
        out.line(format!("B::MountNativeView(p, c, _el, {view_id});"));
        out.line(format!(
            "if (_el) Controls::Register(c, {view_id}, \"native_view\", [c]() {{ return {view_label}; }}, nullptr, Actions{{.focus = B::FocusOf(_el)}});"
        ));

        for entry in &info.entries {
            self.emit_native_control_registration(out, info.id, entry);
        }
        out.close("}");
    }

    fn native_view_qml(&self, out: &mut Out, info: &NativeViewInfo<'_>, sym: &str, path: &str) {
        let view_id = string(info.id);
        let view_label = self.text(info.label);
        let entry_rel = self.native_entry_rel(sym, path);
        let qrc_url = qstring(&format!("qrc:/bern/{entry_rel}"));

        out.open("{");
        out.line("B::QmlNativeHost _host;");
        out.line(format!("_host.id = {view_id};"));
        out.line(format!("_host.url = {qrc_url};"));
        out.line(format!("_host.label = [c]() {{ return {view_label}; }};"));
        out.line("_host.isDark = [c]() { B::themeTick.Get(); return B::IsDark(c.win); };");
        out.line("_host.themeRole = [c](char const* role) { B::themeTick.Get(); bool dark = B::IsDark(c.win); return B::ColorOf(c.win, dark, B::Paint(role)); };");

        for val in &info.values {
            let name = string(&snake_ident(val.name));
            let expr = self.expr(val.expr);
            out.line(format!(
                "_host.values.push_back({{{name}, [c]() {{ return {expr}; }}}});"
            ));
        }
        for text in &info.texts {
            let name = string(&snake_ident(text.name));
            let txt = self.text(text.text);
            out.line(format!(
                "_host.texts.push_back({{{name}, [c]() {{ return {txt}; }}}});"
            ));
        }
        for draft in &info.drafts {
            let name = string(&snake_ident(draft.name));
            let fref = self.field_ref(draft.field);
            out.line(format!(
                "_host.drafts.push_back({{{name}, [c]() {{ return c.Read({fref}); }}, [c](Value const& v) {{ c.Write({fref}, v); }}}});"
            ));
        }

        // Bindings for declared Bern entries, reused both by QML host and CLI registration.
        for entry in &info.entries {
            let sid = snake_ident(entry.id);
            let sid_str = string(&sid);
            let lbl = self.text(entry.label);
            out.line(format!("auto _lbl_{sid} = [c]() {{ return {lbl}; }};"));
            match entry.kind {
                NativeEntryKind::Action => {
                    let body = self.action_body(entry.action);
                    out.line(format!("auto _act_{sid} = [c]() {{ {body}; }};"));
                    out.line(format!(
                        "_host.actions.push_back({{{sid_str}, _lbl_{sid}, _act_{sid}}});"
                    ));
                }
                NativeEntryKind::Number {
                    current,
                    min,
                    max,
                    step,
                } => {
                    let expr = self.expr(current);
                    let body = self.native_controlled_body(entry.action, current, "clamped");
                    out.line(format!(
                        "auto _get_{sid} = [c]() {{ return R::AsDouble({expr}); }};"
                    ));
                    out.line(format!(
                        "auto _set_{sid} = [c](double raw) {{ double clamped = (std::clamp)(raw, {}, {}); {body}; }};",
                        float(min),
                        float(max)
                    ));
                    let step_expr = step
                        .map(|s| format!("std::optional<double>({})", float(s)))
                        .unwrap_or_else(|| "std::nullopt".into());
                    out.line(format!(
                        "_host.numbers.push_back({{{sid_str}, _lbl_{sid}, _get_{sid}, {}, {}, {step_expr}, _set_{sid}}});",
                        float(min),
                        float(max)
                    ));
                }
                NativeEntryKind::Bool { checked } => {
                    let expr = self.expr(checked);
                    let body = self.native_controlled_body(entry.action, checked, "val");
                    out.line(format!(
                        "auto _get_{sid} = [c]() {{ return R::Truthy({expr}); }};"
                    ));
                    out.line(format!("auto _set_{sid} = [c](bool val) {{ {body}; }};"));
                    out.line(format!(
                        "_host.bools.push_back({{{sid_str}, _lbl_{sid}, _get_{sid}, _set_{sid}}});"
                    ));
                }
                NativeEntryKind::Input { current } => {
                    let expr = self.expr(current);
                    let body = self.native_controlled_body(entry.action, current, "utf8");
                    out.line(format!(
                        "auto _get_{sid} = [c]() {{ return R::Plain({expr}); }};"
                    ));
                    out.line(format!(
                        "auto _set_{sid} = [c](QString const& val) {{ std::string utf8 = bern::Utf8(val); {body}; }};"
                    ));
                    out.line(format!(
                        "_host.inputs.push_back({{{sid_str}, _lbl_{sid}, _get_{sid}, _set_{sid}}});"
                    ));
                }
            }
        }

        out.line("B::MountQmlNativeView(p, c, std::move(_host));");

        // Register all declared Bern functional entries in `Controls` for CLI access.
        for entry in &info.entries {
            self.emit_qml_control_registration(out, info.id, entry);
        }
        out.close("}");
    }

    fn emit_native_control_registration(
        &self,
        out: &mut Out,
        view_id: &str,
        entry: &NativeEntryInfo<'_>,
    ) {
        let local_id = string(&entry.local_target(view_id));
        let role = std_string(entry.role());
        let enabled = match entry.enabled {
            Some(expr) => format!("[c]() {{ return R::Truthy({}); }}", self.expr(expr)),
            None => "[]() { return true; }".into(),
        };
        let sid = snake_ident(entry.id);
        let actions = match entry.kind {
            NativeEntryKind::Action => {
                format!("Actions{{.activate = _actions.{sid}}}")
            }
            NativeEntryKind::Number { .. } => {
                format!(
                    "Actions{{.setNumber = _actions.set_{sid}, .value = [_p = _props.{sid}]() -> std::optional<std::string> {{ return bern::Utf8(R::Plain(Value::Float(_p()))); }}}}"
                )
            }
            NativeEntryKind::Bool { .. } => {
                format!(
                    "Actions{{.setBool = _actions.set_{sid}, .value = [_p = _props.{sid}]() -> std::optional<std::string> {{ return std::string(_p() ? \"true\" : \"false\"); }}}}"
                )
            }
            NativeEntryKind::Input { .. } => {
                let submit = self.action_body(entry.action);
                format!(
                    "Actions{{.edit = [_a = _actions.set_{sid}](std::string const& s) {{ _a(bern::Wide(s)); }}, .submit = [c]() {{ {submit}; }}, .value = [_p = _props.{sid}]() -> std::optional<std::string> {{ return bern::Utf8(_p()); }}}}"
                )
            }
        };
        out.line(format!(
            "Controls::Register(c, {local_id}, {role}, _props.{sid}_label, {enabled}, {actions});"
        ));
    }

    fn emit_qml_control_registration(
        &self,
        out: &mut Out,
        view_id: &str,
        entry: &NativeEntryInfo<'_>,
    ) {
        let local_id = string(&entry.local_target(view_id));
        let role = std_string(entry.role());
        let enabled = match entry.enabled {
            Some(expr) => format!("[c]() {{ return R::Truthy({}); }}", self.expr(expr)),
            None => "[]() { return true; }".into(),
        };
        let sid = snake_ident(entry.id);
        let actions = match entry.kind {
            NativeEntryKind::Action => {
                format!("Actions{{.activate = _act_{sid}}}")
            }
            NativeEntryKind::Number { .. } => {
                format!(
                    "Actions{{.setNumber = _set_{sid}, .value = [_p = _get_{sid}]() -> std::optional<std::string> {{ return bern::Utf8(R::Plain(Value::Float(_p()))); }}}}"
                )
            }
            NativeEntryKind::Bool { .. } => {
                format!(
                    "Actions{{.setBool = _set_{sid}, .value = [_p = _get_{sid}]() -> std::optional<std::string> {{ return std::string(_p() ? \"true\" : \"false\"); }}}}"
                )
            }
            NativeEntryKind::Input { .. } => {
                let submit = self.action_body(entry.action);
                format!(
                    "Actions{{.edit = [_a = _set_{sid}](std::string const& s) {{ _a(bern::Wide(s)); }}, .submit = [c]() {{ {submit}; }}, .value = [_p = _get_{sid}]() -> std::optional<std::string> {{ return bern::Utf8(_p()); }}}}"
                )
            }
        };
        out.line(format!(
            "Controls::Register(c, {local_id}, {role}, _lbl_{sid}, {enabled}, {actions});"
        ));
    }

    fn native_controlled_body(&self, action: &Action, controlled: &Expr, var: &str) -> String {
        let pack_var = |ty: &Type| match ty {
            Type::Int => format!("Value::Int(static_cast<int64_t>(std::llround({var})))"),
            Type::Float => format!("Value::Float({var})"),
            Type::Bool => format!("Value::Bool({var})"),
            Type::Text => format!("Value::Text({var})"),
            _ => format!("Value::Float({var})"),
        };
        match action {
            Action::Engine { command, args } => {
                let values: Vec<_> = args
                    .iter()
                    .map(|arg| {
                        if arg == controlled {
                            pack_var(&arg.ty)
                        } else {
                            self.expr(arg)
                        }
                    })
                    .collect();
                format!("Dispatch(c, {command}, Values{{{}}})", values.join(", "))
            }
            Action::Session { field, op } => {
                let target = self.field_ref(field);
                match op {
                    bern_ir::SessionOp::Set { value } if value == controlled => {
                        format!("c.Write({target}, {})", pack_var(&field.ty))
                    }
                    _ => self.action_body(action),
                }
            }
            _ => self.action_body(action),
        }
    }
}
