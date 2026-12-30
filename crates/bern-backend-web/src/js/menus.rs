//! Search fields and their items, menus and toolbars.

use super::{Generator, Out, local, number, string};
use bern_ir::{Element, Node, Prop};

impl Generator<'_> {
    pub(super) fn search(&self, out: &mut Out, element: &Element) {
        let palette = element.keyword("style") == Some("palette");
        let props = Self::props(vec![
            ("id", Some(self.id(element))),
            ("field", self.field(element, "value")),
            ("prompt", self.text_prop(element, "prompt")),
            ("panelPrompt", self.text_prop(element, "panel_prompt")),
            ("width", element.number("width").map(number)),
            ("height", element.number("height").map(number)),
            ("fontSize", element.number("font_size").map(number)),
            // The palette's field shows the key that opens it.
            (
                "shortcut",
                palette
                    .then(|| self.shortcut_keys(element, "shortcut"))
                    .flatten(),
            ),
            (
                "suggest",
                (element.keyword("suggest") == Some("true")).then(|| "true".into()),
            ),
            (
                "iconOnly",
                (palette && element.keyword("display") == Some("icon")).then(|| "true".into()),
            ),
            (
                "autoFocus",
                (!palette && element.keyword("auto_focus") == Some("true")).then(|| "true".into()),
            ),
        ]);
        let submit = self.action_fn(element);
        let function = if palette {
            "B.SearchPalette"
        } else {
            "B.Search"
        };
        if element.children.is_empty() {
            out.line(format!("{function}(p, ctx, {props}, {submit});"));
        } else {
            self.children(
                out,
                &format!("{function}(p, ctx, {props}, {submit}, "),
                &element.children,
                ");",
            );
        }
        self.shortcut(
            out,
            element,
            &format!(
                "() => F.{}(ctx, {})",
                if palette {
                    "activateTarget"
                } else {
                    "focusTarget"
                },
                self.id(element)
            ),
        );
    }

    pub(super) fn search_item(&self, out: &mut Out, element: &Element) {
        let (action, set_file, kinds) = self.file_actions(element);
        let props = Self::props(vec![
            ("id", Some(self.id(element))),
            ("label", self.text_prop(element, "label")),
            ("icon", element.icon("icon").map(string)),
            ("detail", self.text_prop(element, "detail")),
            ("hint", self.text_prop(element, "hint")),
            ("navigation", self.value_prop(element, "navigation")),
            ("setFile", set_file),
            ("fileKinds", kinds),
        ]);
        if element.children.is_empty() {
            out.line(format!("B.SearchItem(p, ctx, {props}, {action});"));
        } else {
            self.children(
                out,
                &format!("B.SearchItem(p, ctx, {props}, {action}, "),
                &element.children,
                ");",
            );
        }
    }

    /// A menu button and its items; dividers are `null`.
    /// The items of a button's `ContextMenu`, `null` for each divider.
    pub(super) fn context_menu(&self, element: &Element) -> Option<String> {
        let items = element.context_menu()?;
        let entries: Vec<String> = items
            .iter()
            .map(|item| {
                if item.kind == "Divider" {
                    return "null".to_string();
                }
                let enabled = item
                    .expr("enabled")
                    .map(|expr| format!("() => {}", self.expr(expr)));
                let checked = item
                    .expr("checked")
                    .map(|expr| format!("() => Boolean({})", self.expr(expr)));
                let (action, set_file, kinds) = self.file_actions(item);
                Self::props(vec![
                    ("id", Some(self.id(item))),
                    ("label", self.text_prop(item, "label")),
                    ("icon", item.icon("icon").map(string)),
                    ("role", Self::keyword(item, "role")),
                    ("checked", checked),
                    ("enabled", enabled),
                    ("action", Some(action)),
                    ("setFile", set_file),
                    ("fileKinds", kinds),
                ])
            })
            .collect();
        Some(format!("[{}]", entries.join(", ")))
    }

    fn has_dynamic_menu_children(nodes: &[Node]) -> bool {
        nodes.iter().any(|node| match node {
            Node::If(_) | Node::IfLet(_) | Node::Match(_) => true,
            Node::Element(element) => {
                element.kind == "ForEach" || Self::has_dynamic_menu_children(&element.children)
            }
            Node::Component(_) => false,
        })
    }

    pub(super) fn menu(&self, out: &mut Out, element: &Element) {
        let props = Self::props(vec![
            ("id", Some(self.id(element))),
            ("label", self.text_prop(element, "label")),
            (
                "hideDisabled",
                (element.keyword("hide_disabled") == Some("true")).then(|| "true".into()),
            ),
            ("icon", element.icon("icon").map(string)),
            ("style", Self::keyword(element, "style")),
            ("shape", Self::keyword(element, "shape")),
            ("height", self.length(element, "height")),
            (
                "bold",
                (element.keyword("bold") == Some("true")).then(|| "true".into()),
            ),
            ("placement", Self::keyword(element, "placement")),
        ]);
        if Self::has_dynamic_menu_children(&element.children) {
            out.open(format!("B.Menu(p, ctx, {props}, () => {{"));
            out.line("const out = [];");
            self.menu_nodes(out, &element.children);
            out.line("return out;");
            out.close("});");
            return;
        }
        let mut shortcuts = Vec::new();
        out.open(format!("B.Menu(p, ctx, {props}, ["));
        for node in &element.children {
            let Node::Element(item) = node else { continue };
            if item.kind == "Divider" {
                out.line("null,");
                continue;
            }
            let enabled = item
                .expr("enabled")
                .map(|expr| format!("() => {}", self.expr(expr)));
            let checked = item
                .expr("checked")
                .map(|expr| format!("() => Boolean({})", self.expr(expr)));
            let (action, set_file, kinds) = self.file_actions(item);
            if item.prop("shortcut").is_some() {
                shortcuts.push((item, action.clone()));
            }
            out.line(format!(
                "{},",
                Self::props(vec![
                    ("id", Some(self.id(item))),
                    ("label", self.text_prop(item, "label")),
                    ("icon", item.icon("icon").map(string)),
                    ("role", Self::keyword(item, "role")),
                    ("checked", checked),
                    ("enabled", enabled),
                    ("action", Some(action)),
                    ("setFile", set_file),
                    ("fileKinds", kinds),
                ])
            ));
        }
        out.close("]);");
        for (item, action) in shortcuts {
            self.shortcut(out, item, &action);
        }
    }

    fn menu_nodes(&self, out: &mut Out, nodes: &[Node]) {
        for node in nodes {
            match node {
                Node::Element(element) => match element.kind.as_str() {
                    "Divider" => out.line("out.push(null);"),
                    "MenuItem" => {
                        let enabled = element
                            .expr("enabled")
                            .map(|expr| format!("() => {}", self.expr(expr)));
                        let checked = element
                            .expr("checked")
                            .map(|expr| format!("() => Boolean({})", self.expr(expr)));
                        let shortcut = self.shortcut_keys(element, "shortcut");
                        let (action, set_file, kinds) = self.file_actions(element);
                        out.line(format!(
                            "out.push({});",
                            Self::props(vec![
                                ("id", Some(self.id(element))),
                                ("label", self.text_prop(element, "label")),
                                ("icon", element.icon("icon").map(string)),
                                ("role", Self::keyword(element, "role")),
                                ("checked", checked),
                                ("enabled", enabled),
                                ("shortcut", shortcut),
                                ("action", Some(action)),
                                ("setFile", set_file),
                                ("fileKinds", kinds),
                                ("ctx", Some("ctx".into())),
                            ])
                        ));
                    }
                    "ForEach" => {
                        let (Some(items), Some(template)) =
                            (element.expr("items"), &element.template)
                        else {
                            continue;
                        };
                        out.open(format!(
                            "for (const _row of ({} ?? [])) {{",
                            self.expr(items)
                        ));
                        out.line(format!("const {} = () => _row;", local(&template.var)));
                        if let Some(Prop::Key { name, .. }) = element.prop("key") {
                            out.line(format!("const _key = () => String(_row.{name});"));
                            out.line(
                                "const _ctx = { ...ctx, key: _key, keys: [...(ctx.keys ?? []), _key] };",
                            );
                            out.open("{");
                            out.line("const ctx = _ctx;");
                            self.menu_nodes(out, &element.children);
                            out.close("}");
                        } else {
                            self.menu_nodes(out, &element.children);
                        }
                        out.close("}");
                    }
                    _ => {}
                },
                Node::If(node) => {
                    for (index, (condition, body)) in node.branches.iter().enumerate() {
                        if index == 0 {
                            out.open(format!("if ({}) {{", self.expr(condition)));
                        } else {
                            out.indent -= 1;
                            out.open(format!("}} else if ({}) {{", self.expr(condition)));
                        }
                        self.menu_nodes(out, body);
                    }
                    if !node.otherwise.is_empty() {
                        out.indent -= 1;
                        out.open("} else {");
                        self.menu_nodes(out, &node.otherwise);
                    }
                    out.close("}");
                }
                Node::IfLet(node) => {
                    out.open("{");
                    out.line(format!("const _v = {};", self.expr(&node.value)));
                    out.open("if (_v !== null) {");
                    out.line(format!("const {} = () => _v;", local(&node.var)));
                    self.menu_nodes(out, &node.then);
                    if !node.otherwise.is_empty() {
                        out.indent -= 1;
                        out.open("} else {");
                        self.menu_nodes(out, &node.otherwise);
                    }
                    out.close("}");
                    out.close("}");
                }
                Node::Match(node) => {
                    self.menu_match(out, node, MenuMatchTarget::Menu);
                }
                Node::Component(_) => {}
            }
        }
    }

    /// Toolbar children before the spacer occupy the leading title-bar
    /// slot; children after it occupy the ordinary trailing slot.
    pub(super) fn toolbar(&self, out: &mut Out, element: &Element) {
        if let Some(index) = element
            .children
            .iter()
            .position(|node| matches!(node, Node::Element(child) if child.kind == "Spacer"))
        {
            self.children(
                out,
                "B.tools(ctx, ",
                &element.children[..index],
                ", { placement: \"leading\" });",
            );
            self.children(out, "B.tools(ctx, ", &element.children[index + 1..], ");");
        } else {
            self.children(out, "B.tools(ctx, ", &element.children, ");");
        }
    }

    /// A `Table`: its columns, each a heading and a cell builder taking
    /// the row, its row menu, and its primary action.
    pub(super) fn table(&self, out: &mut Out, element: &Element) {
        let (Some(items), Some(template), Some(Prop::Key { name, .. })) = (
            element.expr("items"),
            &element.template,
            element.prop("key"),
        ) else {
            return;
        };
        out.open(format!(
            "B.Table(p, ctx, {}, [",
            Self::props(vec![
                ("id", Some(self.id(element))),
                ("label", self.text_prop(element, "label")),
                ("selection", self.field(element, "selection")),
                ("items", Some(format!("() => {}", self.expr(items)))),
                ("key", Some(format!("(v) => v.{name}"))),
            ])
        ));
        let mut menu = Vec::new();
        for node in &element.children {
            let Node::Element(part) = node else { continue };
            match part.kind.as_str() {
                "TableColumn" => {
                    out.open("{");
                    out.line(format!(
                        "...{},",
                        Self::props(vec![
                            ("title", self.text_prop(part, "title")),
                            ("width", part.number("width").map(number)),
                            ("sorted", self.value_prop(part, "sorted")),
                            ("descending", self.value_prop(part, "descending")),
                            ("sort", part.action.as_ref().map(|_| self.action_fn(part))),
                        ])
                    ));
                    out.open(format!("cell: (p, ctx, {}) => {{", local(&template.var)));
                    self.nodes(out, &part.children);
                    out.close("},");
                    out.close("},");
                }
                "TableMenu" => menu.extend(part.children.iter().filter_map(|node| match node {
                    Node::Element(item) => Some(item),
                    _ => None,
                })),
                _ => {}
            }
        }
        out.close("], [");
        out.indent += 1;
        let mut shortcuts = Vec::new();
        for item in menu {
            if item.kind == "Divider" {
                out.line("null,");
                continue;
            }
            let enabled = item
                .expr("enabled")
                .map(|expr| format!("() => {}", self.expr(expr)));
            let checked = item
                .expr("checked")
                .map(|expr| format!("() => Boolean({})", self.expr(expr)));
            let (action, set_file, kinds) = self.file_actions(item);
            if item.prop("shortcut").is_some() {
                shortcuts.push((item, action.clone()));
            }
            out.line(format!(
                "{},",
                Self::props(vec![
                    ("id", Some(self.id(item))),
                    ("label", self.text_prop(item, "label")),
                    ("icon", item.icon("icon").map(string)),
                    ("role", Self::keyword(item, "role")),
                    ("checked", checked),
                    ("enabled", enabled),
                    ("action", Some(action)),
                    ("setFile", set_file),
                    ("fileKinds", kinds),
                ])
            ));
        }
        out.close(format!(
            "], {});",
            element
                .action
                .as_ref()
                .map(|_| self.action_fn(element))
                .unwrap_or_else(|| "null".into())
        ));
        for (item, action) in shortcuts {
            self.shortcut(out, item, &action);
        }
    }

    /// The application's `MenuBar`: top-level menus and their reactive item
    /// trees, evaluated against the primary window's `ctx`.
    pub(super) fn menu_bar(&self, out: &mut Out) {
        let Some(bar) = &self.app.windows.menu_bar else {
            return;
        };
        let previous = std::mem::replace(&mut *self.current_scope.borrow_mut(), "menu_bar".into());
        out.line("// Application menu bar.");
        out.open("function menuBar(ctx) {");
        out.line("const menus = [];");
        self.menu_bar_top_nodes(out, &bar.children);
        out.line("return menus;");
        out.close("}");
        out.line("");
        *self.current_scope.borrow_mut() = previous;
    }

    fn menu_bar_top_nodes(&self, out: &mut Out, nodes: &[Node]) {
        for node in nodes {
            match node {
                Node::Element(element) => match element.kind.as_str() {
                    "CommandMenu" => {
                        let role = Self::keyword(element, "role").unwrap_or_else(|| "null".into());
                        let label = self
                            .text_prop(element, "label")
                            .unwrap_or_else(|| "null".into());
                        out.open(format!(
                            "menus.push({{ role: {role}, label: {label}, items: () => {{"
                        ));
                        out.line("const out = [];");
                        self.menu_bar_nodes(out, &element.children);
                        out.line("return out;");
                        out.close("} });");
                    }
                    "ForEach" => {
                        let (Some(items), Some(template)) =
                            (element.expr("items"), &element.template)
                        else {
                            continue;
                        };
                        out.open(format!(
                            "for (const _row of ({} ?? [])) {{",
                            self.expr(items)
                        ));
                        out.line(format!("const {} = () => _row;", local(&template.var)));
                        self.menu_bar_top_nodes(out, &element.children);
                        out.close("}");
                    }
                    _ => {}
                },
                Node::If(node) => {
                    for (index, (condition, body)) in node.branches.iter().enumerate() {
                        if index == 0 {
                            out.open(format!("if ({}) {{", self.expr(condition)));
                        } else {
                            out.indent -= 1;
                            out.open(format!("}} else if ({}) {{", self.expr(condition)));
                        }
                        self.menu_bar_top_nodes(out, body);
                    }
                    if !node.otherwise.is_empty() {
                        out.indent -= 1;
                        out.open("} else {");
                        self.menu_bar_top_nodes(out, &node.otherwise);
                    }
                    out.close("}");
                }
                Node::IfLet(node) => {
                    out.open("{");
                    out.line(format!("const _v = {};", self.expr(&node.value)));
                    out.open("if (_v !== null) {");
                    out.line(format!("const {} = () => _v;", local(&node.var)));
                    self.menu_bar_top_nodes(out, &node.then);
                    if !node.otherwise.is_empty() {
                        out.indent -= 1;
                        out.open("} else {");
                        self.menu_bar_top_nodes(out, &node.otherwise);
                    }
                    out.close("}");
                    out.close("}");
                }
                Node::Match(node) => {
                    self.menu_match(out, node, MenuMatchTarget::MenuBarTop);
                }
                Node::Component(_) => {}
            }
        }
    }

    fn menu_bar_nodes(&self, out: &mut Out, nodes: &[Node]) {
        for node in nodes {
            match node {
                Node::Element(element) => match element.kind.as_str() {
                    "CommandItem" => {
                        let enabled = element
                            .expr("enabled")
                            .map(|expr| format!("() => Boolean({})", self.expr(expr)));
                        let checked = element
                            .expr("checked")
                            .map(|expr| format!("() => Boolean({})", self.expr(expr)));
                        let shortcut = self.shortcut_keys(element, "shortcut");
                        let (action, set_file, kinds) = self.file_actions(element);
                        out.line(format!(
                            "out.push({});",
                            Self::props(vec![
                                ("kind", Some("\"item\"".into())),
                                ("id", Some(self.id(element))),
                                ("label", self.text_prop(element, "label")),
                                ("shortcut", shortcut),
                                ("enabled", enabled),
                                ("checked", checked),
                                ("action", Some(action)),
                                ("setFile", set_file),
                                ("fileKinds", kinds),
                            ])
                        ));
                    }
                    "CommandMenu" => {
                        let label = self
                            .text_prop(element, "label")
                            .unwrap_or_else(|| "() => \"\"".into());
                        out.open(format!(
                            "out.push({{ kind: \"submenu\", label: {label}, items: () => {{"
                        ));
                        out.line("const out = [];");
                        self.menu_bar_nodes(out, &element.children);
                        out.line("return out;");
                        out.close("} });");
                    }
                    "Divider" => out.line("out.push({ kind: \"divider\" });"),
                    "ForEach" => {
                        let (Some(items), Some(template)) =
                            (element.expr("items"), &element.template)
                        else {
                            continue;
                        };
                        out.open(format!(
                            "for (const _row of ({} ?? [])) {{",
                            self.expr(items)
                        ));
                        out.line(format!("const {} = () => _row;", local(&template.var)));
                        self.menu_bar_nodes(out, &element.children);
                        out.close("}");
                    }
                    _ => {}
                },
                Node::If(node) => {
                    for (index, (condition, body)) in node.branches.iter().enumerate() {
                        if index == 0 {
                            out.open(format!("if ({}) {{", self.expr(condition)));
                        } else {
                            out.indent -= 1;
                            out.open(format!("}} else if ({}) {{", self.expr(condition)));
                        }
                        self.menu_bar_nodes(out, body);
                    }
                    if !node.otherwise.is_empty() {
                        out.indent -= 1;
                        out.open("} else {");
                        self.menu_bar_nodes(out, &node.otherwise);
                    }
                    out.close("}");
                }
                Node::IfLet(node) => {
                    out.open("{");
                    out.line(format!("const _v = {};", self.expr(&node.value)));
                    out.open("if (_v !== null) {");
                    out.line(format!("const {} = () => _v;", local(&node.var)));
                    self.menu_bar_nodes(out, &node.then);
                    if !node.otherwise.is_empty() {
                        out.indent -= 1;
                        out.open("} else {");
                        self.menu_bar_nodes(out, &node.otherwise);
                    }
                    out.close("}");
                    out.close("}");
                }
                Node::Match(node) => {
                    self.menu_match(out, node, MenuMatchTarget::MenuBarItem);
                }
                Node::Component(_) => {}
            }
        }
    }

    fn menu_match(&self, out: &mut Out, node: &bern_ir::MatchNode, target: MenuMatchTarget) {
        let def = self.types().enum_def(&node.enum_name).expect("enum");
        let unit = def.is_unit_only();
        out.open("{");
        out.line(format!("const _m = {};", self.expr(&node.value)));
        out.line(format!(
            "const _tag = {};",
            if unit { "_m" } else { "_m.tag" }
        ));
        let arms: Vec<_> = node
            .arms
            .iter()
            .filter(|arm| arm.variant.is_some())
            .chain(node.arms.iter().filter(|arm| arm.variant.is_none()))
            .collect();
        for (index, arm) in arms.iter().enumerate() {
            match (index, arm.variant) {
                (0, Some(variant)) => out.open(format!("if (_tag === {variant}) {{")),
                (0, None) => out.open("if (true) {"),
                (_, Some(variant)) => {
                    out.indent -= 1;
                    out.open(format!("}} else if (_tag === {variant}) {{"));
                }
                (_, None) => {
                    out.indent -= 1;
                    out.open("} else {");
                }
            }
            for binding in &arm.bindings {
                out.line(format!(
                    "const {} = () => _m.fields[{}];",
                    local(&binding.name),
                    binding.field
                ));
            }
            match target {
                MenuMatchTarget::MenuBarTop => self.menu_bar_top_nodes(out, &arm.body),
                MenuMatchTarget::MenuBarItem => self.menu_bar_nodes(out, &arm.body),
                MenuMatchTarget::Menu => self.menu_nodes(out, &arm.body),
            }
        }
        if !arms.is_empty() {
            out.close("}");
        }
        out.close("}");
    }
}

#[derive(Clone, Copy)]
enum MenuMatchTarget {
    MenuBarTop,
    MenuBarItem,
    Menu,
}
