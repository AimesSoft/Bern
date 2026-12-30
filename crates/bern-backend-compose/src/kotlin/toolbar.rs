//! Toolbars, side panels, menus and search.

use super::{Ctx, Generator, Out, Scope};
use crate::names::{double, float, member};
use bern_ir::{Element, IfNode, Node, Prop};

impl Generator<'_> {
    pub(super) fn toolbar(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        // Items before a `Spacer` stand at the leading end of the
        // top bar, after its way back; the rest at the trailing end.
        let split = element
            .children
            .iter()
            .position(|node| matches!(node, Node::Element(child) if child.kind == "Spacer"));
        let (leading, trailing) = match split {
            Some(index) => (&element.children[..index], &element.children[index + 1..]),
            None => (&element.children[..0], &element.children[..]),
        };
        out.open("BernChrome(");
        if !leading.is_empty() {
            out.open("leading = {");
            self.nav_walk(out, leading, &|out, item| self.toolbar_item(out, item, ctx));
            out.close("},");
        }
        out.open("actions = {");
        self.nav_walk(out, trailing, &|out, item| {
            self.toolbar_item(out, item, ctx)
        });
        out.close("},");
        out.close(")");
    }

    /// `Search(style: palette)`: a button opening the search over the
    /// window, its results below the field; a `SearchItem` chosen closes
    /// it.
    pub(super) fn search_palette(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let Some(field) = self.field(element, "value") else {
            return;
        };
        let prompt = self
            .text_prop(element, "prompt")
            .unwrap_or_else(|| "\"\"".into());
        let panel = self
            .text_prop(element, "panel_prompt")
            .unwrap_or_else(|| prompt.clone());
        let submit = element
            .action
            .as_ref()
            .map(|a| format!("{{ {} }}", self.action(a)))
            .unwrap_or_else(|| "null".into());
        let size = |name, default: f64| double(element.number(name).unwrap_or(default));
        let target = self.target(element, ctx);
        out.open(format!(
            "BernSearchPalette({target}, {field}, {{ {field} = it }}, {prompt}, {panel}, ({}).dp, ({}).dp, {submit}) {{",
            size("width", 640.0),
            size("height", 480.0)
        ));
        self.nodes(out, &element.children, &ctx.within(Scope::Column));
        out.close("}");
        if let Some(shortcut) = self.shortcut_keys(element, "shortcut") {
            out.line(format!(
                "BernShortcut({shortcut}) {{ BernSearchPalettes.open({target}) }}"
            ));
        }
    }

    fn toolbar_item(&self, out: &mut Out, item: &Element, ctx: &Ctx) {
        match item.kind.as_str() {
            "PopoverButton" => self.popover_button(out, item, ctx, true),
            // A top app bar parts its groups of actions with space.
            "Divider" => out.line("Spacer(Modifier.size(12.dp))"),
            "Button" => {
                let label = self.text_prop(item, "label").unwrap_or_default();
                let (action, file) = self.pressed(item);
                let enabled = self.enabled(item);
                let target = self.target(item, ctx);
                out.line(format!(
                    "BernControl({target}, \"button\", {label}, {enabled}, BernControlActions(activate = {{ {action} }}{file}))"
                ));
                self.shortcut(out, item, &action);
                let repeat_args = self.repeat_args(item);
                match item.icon("icon") {
                    Some(icon) => out.line(format!(
                        "BernIconButton({label}, {}, {enabled}, Modifier.testTag({target}){repeat_args}) {{ {action} }}",
                        Self::icon(Some(icon))
                    )),
                    None => {
                        let repeat_mod = self.repeat_modifier(item, &enabled, &action);
                        out.line(format!(
                            "TextButton(onClick = {{ {action} }}, enabled = {enabled}, modifier = Modifier.testTag({target}){repeat_mod}) {{ Text({label}) }}"
                        ))
                    }
                }
            }
            "Picker" => self.picker_in(out, item, ctx, true),
            "Search" if item.keyword("style") == Some("palette") => {
                self.search_palette(out, item, ctx)
            }
            "Search" => {
                let field = self.field(item, "value").expect("search field");
                let prompt = self
                    .text_prop(item, "prompt")
                    .unwrap_or_else(|| "\"\"".into());
                let submit = item
                    .action
                    .as_ref()
                    .map(|a| format!("{{ {} }}", self.action(a)))
                    .unwrap_or_else(|| "null".into());
                let target = self.target(item, ctx);
                let auto_focus = if item.keyword("auto_focus") == Some("true") {
                    ", autoFocus = true"
                } else {
                    ""
                };
                out.open(format!(
                    "BernToolbarSearch({target}, {field}, {{ {field} = it }}, {prompt}, {submit}{auto_focus}) {{"
                ));
                self.nodes(out, &item.children, &ctx.within(Scope::Column));
                out.close("}");
            }
            _ => self.element(out, item, ctx),
        }
    }

    pub(super) fn menu(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let label = self.text_prop(element, "label").unwrap_or_default();
        let hide_disabled = element.keyword("hide_disabled") == Some("true");
        out.line(format!(
            "BernControl({}, \"menu\", {label}, actions = BernControlActions())",
            self.target(element, ctx)
        ));
        self.menu_control_walk(out, &element.children, ctx);
        // `style: icon` shows only the icon, a round button with `height`.
        let icon_only = if element.keyword("style") == Some("icon") {
            ", iconOnly = true"
        } else {
            ""
        };
        let bold = if element.keyword("bold") == Some("true") {
            ", bold = true"
        } else {
            ""
        };
        let placement = element
            .keyword("placement")
            .map(|place| format!(", placement = {}", crate::names::string(place)))
            .unwrap_or_default();
        out.open(format!(
            "BernMenu({label}, {}, Modifier.testTag({}){icon_only}{}{bold}{placement}) {{ dismiss ->",
            Self::icon(element.icon("icon")),
            self.target(element, ctx),
            self.shape_arg(element)
        ));
        self.nav_walk(out, &element.children, &|out, item| {
            if item.kind == "Divider" {
                out.line("HorizontalDivider()");
                return;
            }
            if item.kind != "MenuItem" {
                return;
            }
            let visible = item.expr("enabled").filter(|_| hide_disabled);
            if let Some(visible) = visible {
                out.open(format!("if ({}) {{", self.expr(visible)));
            }
            let item_label = self.text_prop(item, "label").unwrap_or_default();
            let (action, _) = self.pressed(item);
            let checked = item
                .expr("checked")
                .map(|expr| format!(", checked = {}", self.expr(expr)))
                .unwrap_or_default();
            out.line(format!(
                "BernMenuItem({item_label}, {}, {}, destructive = {}{checked}) {{ dismiss(); {action} }}",
                Self::icon(item.icon("icon")),
                self.enabled(item),
                item.keyword("role") == Some("destructive")
            ));
            if visible.is_some() {
                out.close("}");
            }
        });
        out.close("}");
    }

    /// Registers a `Menu`'s `MenuItem`s and their shortcuts as controls through
    /// `if`, `if let`, `match` and `ForEach`, scoping `ForEach` items under
    /// `LocalBernItemKeys` so repeated targets stay distinct.
    fn menu_control_walk(&self, out: &mut Out, nodes: &[Node], ctx: &Ctx) {
        for node in nodes {
            match node {
                Node::Element(element) if element.kind == "ForEach" => {
                    if !has_menu_item(&element.children) {
                        continue;
                    }
                    let (Some(items), Some(template), Some(Prop::Key { name, .. })) = (
                        element.expr("items"),
                        &element.template,
                        element.prop("key"),
                    ) else {
                        continue;
                    };
                    let var = member(&template.var);
                    let key = format!("{var}.{}", member(name));
                    out.open(format!("for ({var} in {}) {{", self.expr(items)));
                    out.open(format!("key(BernKey.of({key})) {{"));
                    out.open(format!(
                        "CompositionLocalProvider(LocalBernItemKeys provides LocalBernItemKeys.current + \"[${{{key}}}]\") {{"
                    ));
                    self.menu_control_walk(out, &element.children, ctx);
                    out.close("}");
                    out.close("}");
                    out.close("}");
                }
                Node::Element(item) if item.kind == "MenuItem" => {
                    let item_label = self.text_prop(item, "label").unwrap_or_default();
                    let (action, file) = self.pressed(item);
                    let checked = item
                        .expr("checked")
                        .map(|expr| {
                            format!(
                                ", value = {{ if ({}) \"checked\" else \"unchecked\" }}",
                                self.expr(expr)
                            )
                        })
                        .unwrap_or_default();
                    out.line(format!(
                        "BernControl({}, \"button\", {item_label}, {}, BernControlActions(activate = {{ {action} }}{file}{checked}))",
                        self.target(item, ctx),
                        self.enabled(item)
                    ));
                    self.shortcut(out, item, &action);
                }
                Node::Element(_) | Node::Component(_) => {}
                Node::If(node) if has_menu_item_in_if(node) => {
                    self.if_node(out, node, &Ctx::default(), &|out, body| {
                        self.menu_control_walk(out, body, ctx);
                    });
                }
                Node::IfLet(node)
                    if has_menu_item(&node.then) || has_menu_item(&node.otherwise) =>
                {
                    self.if_let(out, node, &|out, body| {
                        self.menu_control_walk(out, body, ctx);
                    });
                }
                Node::Match(node) if node.arms.iter().any(|arm| has_menu_item(&arm.body)) => {
                    self.match_node(out, node, &|out, body| {
                        self.menu_control_walk(out, body, ctx);
                    });
                }
                Node::If(_) | Node::IfLet(_) | Node::Match(_) => {}
            }
        }
    }

    /// The items of a `ContextMenu` as controls, reached while it is closed.
    pub(super) fn menu_controls(&self, out: &mut Out, items: &[&Element], ctx: &Ctx) {
        for item in items.iter().filter(|item| item.kind == "MenuItem") {
            let item_label = self.text_prop(item, "label").unwrap_or_default();
            let (action, file) = self.pressed(item);
            let checked = item
                .expr("checked")
                .map(|expr| {
                    format!(
                        ", value = {{ if ({}) \"checked\" else \"unchecked\" }}",
                        self.expr(expr)
                    )
                })
                .unwrap_or_default();
            out.line(format!(
                "BernControl({}, \"button\", {item_label}, {}, BernControlActions(activate = {{ {action} }}{file}{checked}))",
                self.target(item, ctx),
                self.enabled(item)
            ));
            self.shortcut(out, item, &action);
        }
    }

    /// The items of an open `ContextMenu`, which close it as they run.
    pub(super) fn menu_items(&self, out: &mut Out, items: &[&Element]) {
        for item in items {
            if item.kind == "Divider" {
                out.line("HorizontalDivider()");
                continue;
            }
            let item_label = self.text_prop(item, "label").unwrap_or_default();
            let (action, _) = self.pressed(item);
            let checked = item
                .expr("checked")
                .map(|expr| format!(", checked = {}", self.expr(expr)))
                .unwrap_or_default();
            out.line(format!(
                "BernMenuItem({item_label}, {}, {}, destructive = {}{checked}) {{ dismiss(); {action} }}",
                Self::icon(item.icon("icon")),
                self.enabled(item),
                item.keyword("role") == Some("destructive")
            ));
        }
    }

    /// A button, inside the long-press menu of its `ContextMenu` when it
    /// has one. The menu's items are controls too, reached while it is
    /// closed.
    pub(super) fn context_menu(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let Some(items) = element.context_menu() else {
            self.button(out, element, ctx);
            return;
        };
        self.menu_controls(out, &items, ctx);
        out.open("BernContextMenu({ dismiss ->");
        self.menu_items(out, &items);
        out.close("}) {");
        out.indent += 1;
        // Inside the menu's box, not the row or column around it.
        self.button(out, element, &ctx.within(Scope::Other));
        out.close("}");
    }

    pub(super) fn inspector(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let field = self.field(element, "presented").expect("bool field");
        out.open(format!(
            "BernInspector({field}, onDismiss = {{ {field} = false }}) {{"
        ));
        self.nodes(out, &element.children, &ctx.within(Scope::Column));
        out.close("}");
    }

    pub(super) fn search(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let field = self.field(element, "value").expect("search field");
        let prompt = self
            .text_prop(element, "prompt")
            .unwrap_or_else(|| "\"\"".into());
        let action = element.action.as_ref().map(|a| self.action(a));
        let target = self.target(element, ctx);
        let submit = action
            .as_ref()
            .map(|action| format!(", submit = {{ {action} }}"))
            .unwrap_or_default();
        out.line(format!(
            "BernControl({target}, \"search\", {prompt}, actions = BernControlActions(edit = {{ {field} = it }}{submit}, value = {{ {field} }}))"
        ));
        // The field's own size and text size, standing in the page.
        let mut extra = String::new();
        if let Some(width) = element.number("width") {
            extra.push_str(&format!(
                ", width = {}.dp",
                float(width).trim_end_matches('f')
            ));
        }
        if let Some(height) = element.number("height") {
            extra.push_str(&format!(
                ", height = {}.dp",
                float(height).trim_end_matches('f')
            ));
        }
        if let Some(size) = element.number("font_size") {
            extra.push_str(&format!(", fontSize = {}", float(size)));
        }
        if element.keyword("auto_focus") == Some("true") {
            extra.push_str(", autoFocus = true");
        }
        // In a row the field takes the room its neighbours leave, as a text
        // field does, so a button beside it stays in view.
        let weight = if ctx.scope == Scope::Row {
            ".weight(1f)"
        } else {
            ""
        };
        out.line(format!(
            "BernSearchField({field}, {{ {field} = it }}, {prompt}, {}, Modifier{weight}.testTag({target}){extra})",
            action
                .map(|action| format!("{{ {action} }}"))
                .unwrap_or_else(|| "null".into())
        ));
        // Results show below the field while there is a search, or always
        // with `suggest`.
        if !element.children.is_empty() {
            let shown = if element.keyword("suggest") == Some("true") {
                "true".to_string()
            } else {
                format!("{field}.isNotEmpty()")
            };
            out.open(format!("if ({shown}) {{"));
            out.open("Column(Modifier.fillMaxWidth()) {");
            self.nodes(out, &element.children, &ctx.within(Scope::Column));
            out.close("}");
            out.close("}");
        }
    }
}

fn has_menu_item(nodes: &[Node]) -> bool {
    nodes.iter().any(|node| match node {
        Node::Element(element) if element.kind == "MenuItem" => true,
        Node::Element(element) if element.kind == "ForEach" => has_menu_item(&element.children),
        Node::Element(_) | Node::Component(_) => false,
        Node::If(node) => has_menu_item_in_if(node),
        Node::IfLet(node) => has_menu_item(&node.then) || has_menu_item(&node.otherwise),
        Node::Match(node) => node.arms.iter().any(|arm| has_menu_item(&arm.body)),
    })
}

fn has_menu_item_in_if(node: &IfNode) -> bool {
    node.branches.iter().any(|(_, body)| has_menu_item(body)) || has_menu_item(&node.otherwise)
}
