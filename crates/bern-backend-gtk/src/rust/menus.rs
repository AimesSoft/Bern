//! Search fields and menus.

use super::{Generator, Out, some, string};
use bern_ir::{Element, Node, Prop};

impl Generator<'_> {
    pub(super) fn search(&self, out: &mut Out, element: &Element) {
        let palette = element.keyword("style") == Some("palette");
        let (function, run) = if palette {
            ("SearchPalette", "activate_target")
        } else {
            ("Search", "focus_target")
        };
        if element.children.is_empty() {
            out.line(format!(
                "b::{function}(p, c, {}, {}, None);",
                self.search_props(element),
                self.action(element),
            ));
        } else {
            self.children(
                out,
                &format!(
                    "b::{function}(p, c, {}, {}, Some(",
                    self.search_props(element),
                    self.action(element),
                ),
                &element.children,
                "));",
            );
        }
        self.shortcut(out, element, &format!("b::{run}(c, {})", self.id(element)));
        if !palette {
            self.auto_focus(out, element);
        }
    }

    pub(super) fn search_item(&self, out: &mut Out, element: &Element) {
        let props = format!(
            "b::SearchItemProps {{ id: {}, label: {}, icon: {}, detail: {}, hint: {}, navigation: {}, pick: {} }}",
            self.id(element),
            some(self.text_prop(element, "label")),
            Self::icon(element, "icon"),
            some(self.text_prop(element, "detail")),
            some(self.text_prop(element, "hint")),
            self.value(element, "navigation"),
            self.pick(element),
        );
        if element.children.is_empty() {
            out.line(format!(
                "b::SearchItem(p, c, {props}, {}, None);",
                self.action(element)
            ));
        } else {
            self.children(
                out,
                &format!(
                    "b::SearchItem(p, c, {props}, {}, Some(",
                    self.action(element)
                ),
                &element.children,
                "));",
            );
        }
    }

    pub(super) fn search_props(&self, element: &Element) -> String {
        format!(
            "b::SearchProps {{ id: {}, field: {}, prompt: {}, panel_prompt: {}, width: {}, height: {}, font_size: {}, suggest: {}, icon_only: {} }}",
            self.id(element),
            some(self.field(element, "value")),
            some(self.text_prop(element, "prompt")),
            some(self.text_prop(element, "panel_prompt")),
            Self::number(element, "width"),
            Self::number(element, "height"),
            Self::number(element, "font_size"),
            element.keyword("suggest") == Some("true"),
            element.keyword("display") == Some("icon"),
        )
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

    /// A menu button and its items; dividers are `None`.
    pub(super) fn menu(&self, out: &mut Out, element: &Element) {
        let props = format!(
            "b::MenuProps {{ id: {}, label: {}, icon: {}, icon_only: {}, shape: {}, hide_disabled: {}, placement: {}, bold: {} }}",
            self.id(element),
            some(self.text_prop(element, "label")),
            Self::icon(element, "icon"),
            element.keyword("style") == Some("icon"),
            self.shape(element),
            element.keyword("hide_disabled") == Some("true"),
            Self::keyword(element, "placement"),
            element.keyword("bold") == Some("true"),
        );
        if Self::has_dynamic_menu_children(&element.children) {
            out.open(format!("b::menu_dynamic(p, c, {props}, |c| {{"));
            out.line("let mut out: Vec<Option<b::DynamicMenuEntry>> = Vec::new();");
            self.menu_nodes(out, &element.children);
            out.line("out");
            out.close("});");
            return;
        }
        out.open(format!("b::Menu(p, c, {props}, vec!["));
        let mut shortcuts = Vec::new();
        for node in &element.children {
            let Node::Element(item) = node else { continue };
            if item.kind == "Divider" {
                out.line("None,");
                continue;
            }
            if item.prop("shortcut").is_some() {
                shortcuts.push(item);
            }
            out.line(format!("{},", self.menu_item(item)));
        }
        out.close("]);");
        for item in shortcuts {
            self.shortcut(
                out,
                item,
                &format!("b::activate_target(c, {})", self.id(item)),
            );
        }
    }

    fn menu_nodes(&self, out: &mut Out, nodes: &[Node]) {
        for node in nodes {
            match node {
                Node::Element(element) => match element.kind.as_str() {
                    "Divider" => out.line("out.push(None);"),
                    "MenuItem" => {
                        let shortcut = match element.prop("shortcut") {
                            Some(Prop::Keyword { value }) => {
                                format!("Some(b::MenuShortcut::Fixed({}))", string(value))
                            }
                            _ => match self.bound_keys(element, "shortcut") {
                                Some(keys) => format!("Some(b::MenuShortcut::Bound({keys}))"),
                                None => "None".into(),
                            },
                        };
                        out.line(format!(
                            "out.push(Some(b::DynamicMenuEntry {{ ctx: c.clone(), item: {}, shortcut: {shortcut} }}));",
                            self.menu_item_struct(element),
                        ));
                    }
                    "ForEach" => {
                        let (Some(items), Some(template)) =
                            (element.expr("items"), &element.template)
                        else {
                            continue;
                        };
                        out.open(format!("for row in rt::as_list({}) {{", self.expr(items)));
                        if let Some(Prop::Key { field, .. }) = element.prop("key") {
                            out.line(format!(
                                "let key = rt::key_text(&rt::at(row.clone(), &[{field}]));"
                            ));
                            out.line(format!(
                                "let c = &c.with_local({}, Rc::new(move || row.clone())).with_key(Rc::new(move || key.clone()));",
                                string(&template.var)
                            ));
                        } else {
                            out.line(format!(
                                "let c = &c.with_local({}, Rc::new(move || row.clone()));",
                                string(&template.var)
                            ));
                        }
                        self.menu_nodes(out, &element.children);
                        out.close("}");
                    }
                    _ => {}
                },
                Node::If(node) => {
                    for (index, (condition, body)) in node.branches.iter().enumerate() {
                        if index == 0 {
                            out.open(format!("if {} {{", self.condition(condition)));
                        } else {
                            out.indent -= 1;
                            out.open(format!("}} else if {} {{", self.condition(condition)));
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
                    out.open(format!(
                        "if let Some(value) = rt::some({}) {{",
                        self.expr(&node.value)
                    ));
                    out.line(format!(
                        "let c = &c.with_local({}, Rc::new(move || value.clone()));",
                        string(&node.var)
                    ));
                    self.menu_nodes(out, &node.then);
                    if !node.otherwise.is_empty() {
                        out.indent -= 1;
                        out.open("} else {");
                        self.menu_nodes(out, &node.otherwise);
                    }
                    out.close("}");
                }
                Node::Match(node) => {
                    out.open("{");
                    out.line(format!("let value = {};", self.expr(&node.value)));
                    out.line("let tag = rt::tag(&value);");
                    let arms = node
                        .arms
                        .iter()
                        .filter(|arm| arm.variant.is_some())
                        .chain(node.arms.iter().filter(|arm| arm.variant.is_none()));
                    for (index, arm) in arms.enumerate() {
                        let test = match arm.variant {
                            Some(variant) => format!("tag == Some({variant})"),
                            None => "true".into(),
                        };
                        if index == 0 {
                            out.open(format!("if {test} {{"));
                        } else {
                            out.indent -= 1;
                            out.open(format!("}} else if {test} {{"));
                        }
                        for binding in &arm.bindings {
                            out.line(format!(
                                "let c = &c.with_local({}, {{ let value = value.clone(); Rc::new(move || rt::payload(value.clone(), {})) }});",
                                string(&binding.name),
                                binding.field
                            ));
                        }
                        self.menu_nodes(out, &arm.body);
                    }
                    if !node.arms.is_empty() {
                        out.close("}");
                    }
                    out.close("}");
                }
                Node::Component(_) => {}
            }
        }
    }

    /// The items of an element's `ContextMenu`, `None` for each divider; an
    /// empty list without one.
    pub(super) fn context_menu(&self, element: &Element) -> String {
        let items = element.context_menu().unwrap_or_default();
        let entries: Vec<String> = items
            .iter()
            .map(|item| {
                if item.kind == "Divider" {
                    "None".to_string()
                } else {
                    self.menu_item(item)
                }
            })
            .collect();
        format!("vec![{}]", entries.join(", "))
    }

    /// One item of a menu or of a table's row menu.
    pub(super) fn menu_item(&self, item: &Element) -> String {
        format!("Some({})", self.menu_item_struct(item))
    }

    fn menu_item_struct(&self, item: &Element) -> String {
        format!(
            "b::MenuItem {{ id: {}, label: {}, icon: {}, role: {}, enabled: {}, checked: {}, action: {}, pick: {}, paste: {} }}",
            self.id(item),
            some(self.text_prop(item, "label")),
            Self::icon(item, "icon"),
            Self::keyword(item, "role"),
            self.enabled(item),
            some(item.expr("checked").map(|checked| self.getter(checked))),
            self.action(item),
            self.pick(item),
            some(self.field(item, "paste")),
        )
    }

    /// A `Table`: its columns, each a heading and the cell of each row, its
    /// row menu, and its primary action.
    pub(super) fn table(&self, out: &mut Out, element: &Element) {
        let (Some(items), Some(template), Some(Prop::Key { field, .. })) = (
            element.expr("items"),
            &element.template,
            element.prop("key"),
        ) else {
            return;
        };
        out.open(format!(
            "b::Table(p, c, b::TableProps {{ id: {}, label: {}, selection: {} }}, {}, {field}, {}, vec![",
            self.id(element),
            some(self.text_prop(element, "label")),
            some(self.field(element, "selection")),
            self.getter(items),
            string(&template.var),
        ));
        let mut menu = Vec::new();
        for node in &element.children {
            let Node::Element(part) = node else { continue };
            match part.kind.as_str() {
                "TableColumn" => {
                    out.open("b::TableColumn {");
                    out.line(format!(
                        "title: {}, width: {}, sorted: {}, descending: {}, sort: {},",
                        some(self.text_prop(part, "title")),
                        Self::number(part, "width"),
                        some(part.expr("sorted").map(|expr| self.getter(expr))),
                        some(part.expr("descending").map(|expr| self.getter(expr))),
                        self.action(part),
                    ));
                    self.children(out, "cell: ", &part.children, ",");
                    out.close("},");
                }
                "TableMenu" => menu.extend(part.children.iter().filter_map(|node| match node {
                    Node::Element(item) => Some(item),
                    _ => None,
                })),
                _ => {}
            }
        }
        out.close("], vec![");
        out.indent += 1;
        for item in &menu {
            if item.kind == "Divider" {
                out.line("None,");
            } else {
                out.line(format!("{},", self.menu_item(item)));
            }
        }
        out.close(format!("], {});", self.action(element)));
        for item in menu.iter().filter(|item| item.prop("shortcut").is_some()) {
            self.shortcut(
                out,
                item,
                &format!("b::activate_target(c, {})", self.id(item)),
            );
        }
    }
}
