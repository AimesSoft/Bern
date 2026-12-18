//! The node tree: children callbacks, elements by kind, control flow,
//! components and windows.

use super::{Generator, Out, local, number, string};
use bern_ir::{
    Action, ComponentArg, ComponentDef, Element, IfLetNode, IfNode, MatchNode, Node, ParamKind,
    WindowDef,
};

impl Generator<'_> {
    pub(super) fn nodes(&self, out: &mut Out, nodes: &[Node]) {
        for node in nodes {
            self.node(out, node);
        }
    }

    /// A children callback: `(p, ctx) => { … }`.
    pub(super) fn children(&self, out: &mut Out, prefix: &str, nodes: &[Node], suffix: &str) {
        self.children_with(out, prefix, &[], nodes, suffix);
    }

    /// A children callback whose first lines act on the container `p`.
    pub(super) fn children_with(
        &self,
        out: &mut Out,
        prefix: &str,
        first: &[String],
        nodes: &[Node],
        suffix: &str,
    ) {
        out.open(format!("{prefix}(p, ctx) => {{"));
        for line in first {
            out.line(line);
        }
        self.nodes(out, nodes);
        out.close(format!("}}{suffix}"));
    }

    /// A container's children callback; with `stagger`, its children take
    /// turns appearing.
    pub(super) fn container_children(
        &self,
        out: &mut Out,
        element: &Element,
        prefix: &str,
        first: &[String],
        suffix: &str,
    ) {
        match element.number("stagger") {
            Some(step) => {
                out.open(format!("{prefix}(p, ctx) => {{"));
                for line in first {
                    out.line(line);
                }
                out.open(format!("F.staggered({}, () => {{", number(step)));
                self.nodes(out, &element.children);
                out.close("});");
                out.close(format!("}}{suffix}"));
            }
            None => self.children_with(out, prefix, first, &element.children, suffix),
        }
    }

    fn node(&self, out: &mut Out, node: &Node) {
        match node {
            // The query owns its subscription outside both the condition and
            // any layout/appearance wrappers of the presentation.
            Node::Element(element) if element.query_presentation().is_some() => {
                self.query(out, element);
            }
            Node::Element(element) => {
                // Transparent `Stack` (`B.Layers`) inside a `SplitView` detail
                // pane often wraps the top-level page `Match` alongside shared
                // overlays; preserve `in_detail_top` across that wrapper only
                // when it has no transitions, hero, skeleton, or stagger of its own.
                let transparent_stack = element.kind == "Stack"
                    && element.skeleton.is_none()
                    && element.number("stagger").is_none()
                    && element.keyword("appear").is_none()
                    && element.keyword("disappear").is_none()
                    && element.keyword("hero").is_none();
                let prev_detail_top = if transparent_stack {
                    self.in_detail_top.get()
                } else {
                    self.in_detail_top.replace(false)
                };
                if element.kind != "Query"
                    && let (Some(active), Some(skeleton_nodes)) =
                        (element.expr("skeleton"), &element.skeleton)
                {
                    let mut real = element.clone();
                    real.props.remove("skeleton");
                    real.props.remove("skeleton_count");
                    real.skeleton = None;
                    let placement = self.placement(element);
                    if let Some(spec) = &placement {
                        out.open(format!("F.Place(p, ctx, {spec}, (p, ctx) => {{"));
                    }
                    out.open(format!(
                        "B.SkeletonHost(p, ctx, () => {},",
                        self.expr(active)
                    ));
                    self.children(out, "", skeleton_nodes, ",");
                    self.children(out, "", &[Node::Element(real)], ");");
                    out.indent -= 1;
                    if placement.is_some() {
                        out.close("});");
                    }
                    self.in_detail_top.set(prev_detail_top);
                    return;
                }
                let placement = self.placement(element);
                if let Some(spec) = &placement {
                    out.open(format!("F.Place(p, ctx, {spec}, (p, ctx) => {{"));
                }
                match self.decoration(element) {
                    Some(spec) => {
                        out.open(format!("F.Decorate(p, ctx, {spec}, (p, ctx) => {{"));
                        self.element_with_events(out, element);
                        out.close("});");
                    }
                    None => self.element_with_events(out, element),
                }
                if placement.is_some() {
                    out.close("});");
                }
                self.in_detail_top.set(prev_detail_top);
            }
            Node::Component(reference) => {
                let component = self.app.component(&reference.component).expect("component");
                let args: Vec<_> = component
                    .params
                    .iter()
                    .filter_map(|param| match &param.kind {
                        ParamKind::Value { .. } => reference
                            .args
                            .iter()
                            .find(|(name, _)| *name == param.name)
                            .and_then(|(_, arg)| match arg {
                                ComponentArg::Value { expr } => {
                                    Some(format!("{}: () => {}", param.name, self.expr(expr)))
                                }
                                _ => None,
                            }),
                        _ => None,
                    })
                    .collect();
                out.line(format!(
                    "c_{}(p, B.child(ctx, {}), {{ {} }});",
                    component.name,
                    string(&component.name),
                    args.join(", ")
                ));
            }
            Node::If(node) => self.if_node(out, node),
            Node::IfLet(node) => self.if_let(out, node),
            Node::Match(node) => self.match_node(out, node),
        }
    }

    /// An element and the pointer events it declares, which
    /// `F.PointerEvents` attaches to the nodes the element makes.
    fn element_with_events(&self, out: &mut Out, element: &Element) {
        match self.pointer_events(element) {
            Some(spec) => {
                out.open(format!("F.PointerEvents(p, ctx, {spec}, (p, ctx) => {{"));
                self.element(out, element);
                out.close("});");
            }
            None => self.element(out, element),
        }
    }

    fn branch_has_transition(
        &self,
        nodes: &[Node],
        seen: &mut std::collections::HashSet<String>,
    ) -> bool {
        nodes.iter().any(|node| match node {
            Node::Element(element) => {
                element.keyword("appear").is_some()
                    || element.keyword("disappear").is_some()
                    || element.keyword("hero").is_some()
                    || self.branch_has_transition(&element.children, seen)
            }
            Node::Component(reference) => {
                seen.insert(reference.component.clone())
                    && self
                        .app
                        .component(&reference.component)
                        .is_some_and(|component| {
                            let found = self
                                .branch_has_transition(std::slice::from_ref(&component.body), seen);
                            seen.remove(&reference.component);
                            found
                        })
            }
            Node::If(branch) => {
                branch
                    .branches
                    .iter()
                    .any(|(_, body)| self.branch_has_transition(body, seen))
                    || self.branch_has_transition(&branch.otherwise, seen)
            }
            Node::IfLet(branch) => {
                self.branch_has_transition(&branch.then, seen)
                    || self.branch_has_transition(&branch.otherwise, seen)
            }
            Node::Match(choice) => choice
                .arms
                .iter()
                .any(|arm| self.branch_has_transition(&arm.body, seen)),
        })
    }

    fn if_node(&self, out: &mut Out, node: &IfNode) {
        let keep_alive = self.in_detail_top.get()
            && !node.branches.iter().any(|(_, body)| {
                self.branch_has_transition(body, &mut std::collections::HashSet::new())
            })
            && !self.branch_has_transition(&node.otherwise, &mut std::collections::HashSet::new());
        let prev_detail_top = self.in_detail_top.replace(false);
        let mut branch = String::new();
        for (index, (condition, _)) in node.branches.iter().enumerate() {
            branch.push_str(&format!("({}) ? {index} : ", self.expr(condition)));
        }
        if node.otherwise.is_empty() {
            branch.push_str("-1");
        } else {
            branch.push_str(&node.branches.len().to_string());
        }
        out.open(format!("B.When(p, ctx, () => {branch}, ["));
        for (_, body) in &node.branches {
            self.children(out, "", body, ",");
        }
        if !node.otherwise.is_empty() {
            self.children(out, "", &node.otherwise, ",");
        }
        if keep_alive {
            out.close("], { keepAlive: true });");
        } else {
            out.close("]);");
        }
        self.in_detail_top.set(prev_detail_top);
    }

    fn if_let(&self, out: &mut Out, node: &IfLetNode) {
        // `if let` binds a live optional value that becomes `null` when
        // switched away; keep destructive mount/unmount so hidden effects
        // never read a null binding.
        let prev_detail_top = self.in_detail_top.replace(false);
        let var = local(&node.var);
        out.open("{");
        out.line(format!("const {var} = () => {};", self.expr(&node.value)));
        out.open(format!(
            "B.When(p, ctx, () => ({var}() !== null ? 0 : {}), [",
            if node.otherwise.is_empty() { "-1" } else { "1" }
        ));
        self.children(out, "", &node.then, ",");
        if !node.otherwise.is_empty() {
            self.children(out, "", &node.otherwise, ",");
        }
        out.close("]);");
        out.close("}");
        self.in_detail_top.set(prev_detail_top);
    }

    fn match_node(&self, out: &mut Out, node: &MatchNode) {
        let def = self.types().enum_def(&node.enum_name).expect("enum");
        let unit = def.is_unit_only();
        // Only unit-only enums (no per-variant payload bindings) opt into
        // KeepAlive so hidden arms never evaluate live `m().fields[i]`
        // against a different variant after switching away.
        let keep_alive = self.in_detail_top.get()
            && unit
            && !node.arms.iter().any(|arm| {
                !arm.bindings.is_empty()
                    || self.branch_has_transition(&arm.body, &mut std::collections::HashSet::new())
            });
        let prev_detail_top = self.in_detail_top.replace(false);
        out.open("{");
        out.line(format!("const m = () => {};", self.expr(&node.value)));
        let tag = if unit { "m()" } else { "m().tag" };
        let explicit: Vec<String> = node
            .arms
            .iter()
            .filter_map(|arm| arm.variant.map(|variant| variant.to_string()))
            .collect();
        let has_default = node.arms.iter().any(|arm| arm.variant.is_none());
        let branch = if has_default {
            format!(
                "() => {{ const t = {tag}; return [{}].includes(t) ? t : \"_\"; }}",
                explicit.join(", ")
            )
        } else {
            format!("() => {tag}")
        };
        out.open(format!("B.When(p, ctx, {branch}, {{"));
        for arm in &node.arms {
            let key = arm
                .variant
                .map(|variant| variant.to_string())
                .unwrap_or_else(|| "\"_\"".into());
            out.open(format!("[{key}]: (p, ctx) => {{"));
            for binding in &arm.bindings {
                out.line(format!(
                    "const {} = () => m().fields[{}];",
                    local(&binding.name),
                    binding.field
                ));
            }
            let delegate_keep_alive = keep_alive
                && arm.variant.is_none()
                && arm.body.len() == 1
                && matches!(
                    &arm.body[0],
                    Node::Match(inner)
                        if self.types().enum_def(&inner.enum_name).is_some_and(|d| d.is_unit_only())
                            && !inner.arms.iter().any(|inner_arm| {
                                !inner_arm.bindings.is_empty()
                                    || self.branch_has_transition(
                                        &inner_arm.body,
                                        &mut std::collections::HashSet::new(),
                                    )
                            })
                );
            if delegate_keep_alive {
                self.in_detail_top.set(true);
            }
            self.nodes(out, &arm.body);
            if delegate_keep_alive {
                self.in_detail_top.set(false);
            }
            out.close("},");
        }
        if keep_alive {
            out.close("}, { keepAlive: true });");
        } else {
            out.close("});");
        }
        out.close("}");
        self.in_detail_top.set(prev_detail_top);
    }

    /// The text a row shows first, used as the name of links.
    pub(super) fn row_label(&self, nodes: &[Node]) -> Option<String> {
        nodes.iter().find_map(|node| match node {
            Node::Element(element) => match element.kind.as_str() {
                "Text" => element.text("content").map(|text| self.text(text)),
                "Label" => element.text("title").map(|text| self.text(text)),
                _ => self.row_label(&element.children),
            },
            Node::Match(node) => {
                let def = self.types().enum_def(&node.enum_name)?;
                let tag = if def.is_unit_only() { "m" } else { "m.tag" };
                let arms = node
                    .arms
                    .iter()
                    .map(|arm| {
                        let label = self.row_label(&arm.body)?;
                        Some(match arm.variant {
                            Some(variant) => format!("case {variant}: return {label};"),
                            None => format!("default: return {label};"),
                        })
                    })
                    .collect::<Option<Vec<_>>>()?;
                Some(format!(
                    "(() => {{ const m = {}; switch ({tag}) {{ {} }} return \"\"; }})()",
                    self.expr(&node.value),
                    arms.join(" ")
                ))
            }
            Node::Component(_) | Node::If(_) | Node::IfLet(_) => None,
        })
    }

    pub(super) fn element(&self, out: &mut Out, element: &Element) {
        match element.kind.as_str() {
            "Text" => self.text_element(out, element),
            "Canvas" => self.canvas(out, element),
            "Label" => self.label(out, element),
            "Button" | "IconButton" => self.button(out, element),
            "TextInput" => self.text_input(out, element),
            "Search" => self.search(out, element),
            "SearchItem" => self.search_item(out, element),
            "Switch" => self.switch(out, element),
            "Slider" => self.slider(out, element),
            "NumberInput" => self.number_input(out, element),
            "DatePicker" => self.date_picker(out, element),
            "TimePicker" => self.time_picker(out, element),
            "ColorPicker" => self.color_picker(out, element),
            "Picker" => self.picker(out, element),
            "Tooltip" => self.tooltip(out, element),
            "Banner" => self.banner(out, element),
            "Disclosure" => self.disclosure(out, element),
            "Alert" => self.alert(out, element),
            "EmptyState" => self.empty_state(out, element),
            "Badge" => self.badge(out, element),
            "Avatar" => self.avatar(out, element),
            "TreeView" => self.tree_view(out, element),
            "SplitPane" => self.split_pane(out, element),
            "Reorderable" => self.reorderable(out, element),
            "BottomSheet" => self.bottom_sheet(out, element),
            "Refreshable" => self.refreshable(out, element),
            "Video" => self.video(out, element),
            "NativeView" => self.native_view(out, element),
            "Query" => self.query(out, element),
            "Form" => self.form(out, element),
            "Section" if self.in_sidebar.get() => self.sidebar_section(out, element),
            "SidebarItem" => self.sidebar_item(out, element),
            "Section" => self.section(out, element),
            "Column" | "Row" => self.column_or_row(out, element),
            "Grid" => self.grid(out, element),
            "Stack" => self.stack(out, element),
            "FocusRegion" => self.children(out, "B.FocusRegion(p, ctx, ", &element.children, ");"),
            "WindowDragArea" => {
                self.children(out, "B.WindowDragArea(p, ctx, ", &element.children, ");")
            }
            "Marquee" => self.marquee(out, element),
            "ScaleBox" | "Positioned" => self.scale_box(out, element),
            "Modal" | "Flow" | "Accordion" => self.sized_container(out, element),
            "Timer" => self.timer(out, element),
            "Watch" => self.watch(out, element),
            "Shortcut" => self.key_shortcut(out, element),
            "ShortcutInput" => self.shortcut_input(out, element),
            "Svg" => self.svg(out, element),
            "WebPage" => self.web_page(out, element),
            "Image" => self.image(out, element),
            "Skeleton" => self.skeleton(out, element),
            "Progress" => self.progress(out, element),
            "Spacer" => out.line("B.Spacer(p);"),
            // A page has no window buttons of its own.
            "WindowButtons" => {}
            "Divider" => out.line("B.Divider(p);"),
            "ScrollView" => self.scroll_view(out, element),
            "Rail" => self.rail(out, element),
            "PopoverButton" => self.popover_button(out, element),
            "Toast" => self.toast(out, element),
            "Inspector" => self.inspector(out, element),
            "ControlGroup" => self.control_group(out, element),
            "SplitButton" => self.split_button(out, element),
            "Drop" => self.drop_zone(out, element),
            "Pinch" | "Swipe" => self.gesture(out, element),
            "ScreenBrightness" => self.screen_brightness(out, element),
            "Toolbar" => self.toolbar(out, element),
            "SplitView" => self.split_view(out, element),
            "Navigation" => self.navigation(out, element),
            "NavLink" => self.nav_link(out, element),
            "List" | "ForEach" => self.list(out, element),
            "PreviewList" => self.preview_list(out, element),
            "Tabs" => self.tabs(out, element),
            "Tab" => self.tab(out, element),
            "Adaptive" => self.adaptive(out, element),
            "Menu" => self.menu(out, element),
            "Table" => self.table(out, element),
            "LanguagePicker" => self.language_picker(out, element),
            "Detail" | "DetailFooter" | "Destination" | "TabAccessory" | "Sidebar"
            | "SidebarHeader"
            | "SidebarFooter" | "WindowSet" | "Window" | "Layout" | "MenuItem" | "AlertAction"
            | "PickerOption"
            | "TableColumn" | "TableMenu" | "ContextMenu" | "DoubleTap" | "WheelUp" | "WheelDown"
            | "Hover"
            // Emitted through `menuBar(ctx)` at startup.
            | "MenuBar" | "CommandMenu" | "CommandItem"
            // Nor a status area.
            | "StatusItem" => {
                // Realized by their parents.
            }
            other => out.line(format!("/* unsupported {other} */")),
        }
    }

    pub(super) fn component(&self, out: &mut Out, component: &ComponentDef) {
        *self.current_scope.borrow_mut() = component.name.clone();
        out.line(format!(
            "// Generated from the `{}` component.",
            component.name
        ));
        out.open(format!("function c_{}(p, ctx, a) {{", component.name));
        for param in &component.params {
            if let ParamKind::Value { .. } = param.kind {
                out.line(format!("const {} = a.{};", local(&param.name), param.name));
            }
        }
        self.node(out, &component.body);
        out.close("}");
        out.line("");
    }

    pub(super) fn window(&self, out: &mut Out, window: &WindowDef) {
        *self.current_scope.borrow_mut() = window.id.clone();
        out.line(format!("// Root of the `{}` window.", window.id));
        out.open(format!("function w_{}(p, ctx) {{", window.id));
        self.node(out, &window.content);
        out.close("}");
        out.line("");
    }

    /// The close check of a window, evaluated against its own drafts.
    pub(super) fn close_check(&self, close: &bern_ir::CloseCheck) -> String {
        // The save command's completion decides whether closing goes on.
        let save = match &close.save {
            Some(Action::Engine { command, args }) => {
                let spec = &self.app.protocol.commands[*command];
                let mut values = vec!["ctx".to_string()];
                values.extend(args.iter().map(|arg| self.expr(arg)));
                values.push("done".into());
                format!(
                    "(done) => C.{}({})",
                    self.app.protocol.command_symbol(spec),
                    values.join(", ")
                )
            }
            _ => "null".into(),
        };
        format!(
            "(win) => {{ const ctx = {{ win, s: win.sessions }}; return {{ needsConfirmation: () => {}, message: () => {}, save: {save} }}; }}",
            self.expr(&close.when),
            self.text(&close.message)
        )
    }
}
