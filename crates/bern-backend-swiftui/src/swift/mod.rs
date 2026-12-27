//! Swift source generation from the IR.
//!
//! Every component becomes a SwiftUI `View` built from standard containers
//! and controls with system styles. Nothing here sets a color, a material or
//! a version-gated API: appearance comes from the SDK and the running macOS.

mod app;
mod commands;
mod content;
mod controls;
mod drawing;
mod expr;
mod layout;
mod motion;
mod native;
mod navigation;
mod table;
mod toolbar;
mod values;
mod windows;

use crate::names::{self, case, double, label, member};
use bern_ir::{
    Application, ComponentArg, ComponentRef, Element, IfLetNode, IfNode, MatchArm, MatchNode, Node,
    ParamKind,
};
use bern_protocol::{EnumDef, TypeTable};
use layout::window_frame;

/// Indented line writer.
#[derive(Default)]
pub struct Out {
    lines: Vec<String>,
    indent: usize,
}

impl Out {
    pub fn line(&mut self, text: impl AsRef<str>) {
        let text = text.as_ref();
        if text.is_empty() {
            self.lines.push(String::new());
        } else {
            self.lines
                .push(format!("{}{}", "    ".repeat(self.indent), text));
        }
    }

    pub fn open(&mut self, text: impl AsRef<str>) {
        self.line(text);
        self.indent += 1;
    }

    pub fn close(&mut self, text: impl AsRef<str>) {
        self.indent = self.indent.saturating_sub(1);
        self.line(text);
    }

    pub fn finish(self) -> String {
        let mut text = self.lines.join("\n");
        text.push('\n');
        text
    }
}

/// What a view body can refer to while generating.
#[derive(Clone, Default)]
struct Ctx {
    component: String,
    /// Swift expression of the enclosing navigation path session field.
    path: Option<String>,
    /// Generating a toolbar group, whose buttons the toolbar draws.
    toolbar: bool,
    /// Explicit `appearance:` (`"dark"` or `"light"`) from an enclosing element
    /// in the same component so inline `Toolbar` items inherit it.
    appearance: Option<String>,
    /// The toolbar group has other items besides this one: they share one
    /// background, which a menu only joins without its indicator.
    shared: bool,
    /// Inside a scroll view that rests items at its center: 2 for its
    /// content, 1 for the items of that content, whose sizes it measures.
    snap_level: u8,
    /// Inside a scroll view whose `position` is bound: the first
    /// repetition's items report where they are.
    scroll_items: bool,
    /// Each direct accordion child fills and clips to its allocated width.
    accordion_corner: Option<String>,
    /// An item of a row, directly or through a condition or repetition: a
    /// spacer there grows only along the row, a divider stands upright.
    row: bool,
    /// Only one spacer in the enclosing row may be lent to its words.
    fold_row_spacer: bool,
    /// An item of a `Flow`, as `row` is: a chip picker's chips are items
    /// of the flow.
    flow: bool,
    /// Written directly in a window, or through a condition there: a
    /// column spans the window's width and a stack fills it.
    window: bool,
    /// The layers of a stack some of whose conditions bring in a moving
    /// layer: each is drawn at its place in the stack by its `zIndex`.
    layers: bool,
    /// Directly inside a `Stack`: an unsized `NativeView` fills both axes.
    in_stack: bool,
    /// Depth inside Swift closures that introduce local bindings (`ForEach`,
    /// `IfLet`, `Match` with bindings, `Query`, `Table`, `navigationDestination`,
    /// anchor/repeat triggers). Outlining only runs when this is `0`.
    local_scope_depth: u32,
    /// True only at the immediate root of a `View` struct (`component` or
    /// outlined sub-view) so the root element is not wrapped again.
    in_outline_root: bool,
    /// True only at the immediate top sibling slice of an outlined chunk view
    /// so it does not re-chunk itself.
    in_chunk_root: bool,
    /// True directly inside a `Grid(cell_ratio: ...)` `SwiftUI.Group` whose
    /// `.bernGridCell()` modifier must apply 1-to-1 to each direct cell view.
    in_fixed_grid_cells: bool,
}

pub(super) struct OutlineState {
    pub(super) owner: String,
    pub(super) header_lines: Vec<String>,
    pub(super) call_args: String,
    pub(super) next_id: usize,
    pub(super) emitted: Vec<String>,
}

/// The system the Swift is generated for. SwiftUI is shared; windows,
/// scenes and a few control styles are not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Macos,
    Ios,
    Tvos,
    Watchos,
}

impl Platform {
    /// Whether the app is a UIKit app: iOS and tvOS share the scene, the
    /// sheets and the host of UIKit.
    pub fn uikit(self) -> bool {
        matches!(self, Platform::Ios | Platform::Tvos)
    }

    /// The system's name in messages.
    pub fn system(self) -> &'static str {
        match self {
            Platform::Macos => "macOS",
            Platform::Ios => "iOS",
            Platform::Tvos => "tvOS",
            Platform::Watchos => "watchOS",
        }
    }
}

pub struct Generator<'a> {
    app: &'a Application,
    platform: Platform,
    app_icons: Vec<(String, Vec<bern_target_api::app_icon::Contour>)>,
    pub(super) outliner: std::cell::RefCell<Option<OutlineState>>,
}

impl<'a> Generator<'a> {
    /// Minimum IR node weight for a component to enable automatic SwiftUI
    /// sub-view outlining. Keeps small components untouched while bounding
    /// SwiftUI generic `View` value-type sizes well below the 1 MB iOS/iPadOS
    /// main-thread stack limit.
    pub(super) const OUTLINE_COMPONENT_THRESHOLD: usize = 32;
    const OUTLINE_ELEMENT_THRESHOLD: usize = 10;
    const OUTLINE_CHUNK_MIN_NODES: usize = 4;
    const OUTLINE_CHUNK_MIN_WEIGHT: usize = 20;
    const OUTLINE_CHUNK_TARGET_WEIGHT: usize = 14;

    pub fn new(app: &'a Application, platform: Platform) -> Self {
        Self {
            app,
            platform,
            app_icons: Vec::new(),
            outliner: std::cell::RefCell::new(None),
        }
    }

    pub(super) fn node_weight(node: &Node) -> usize {
        match node {
            Node::Component(_) => 1,
            Node::Element(element) => Self::element_weight(element),
            Node::If(if_node) => {
                1 + if_node
                    .branches
                    .iter()
                    .map(|(_, body)| Self::nodes_weight(body))
                    .sum::<usize>()
                    + Self::nodes_weight(&if_node.otherwise)
            }
            Node::IfLet(if_let) => {
                1 + Self::nodes_weight(&if_let.then) + Self::nodes_weight(&if_let.otherwise)
            }
            Node::Match(match_node) => {
                1 + match_node
                    .arms
                    .iter()
                    .map(|arm| Self::nodes_weight(&arm.body))
                    .sum::<usize>()
            }
        }
    }

    fn element_weight(element: &Element) -> usize {
        1 + Self::nodes_weight(&element.children)
            + element
                .skeleton
                .as_ref()
                .map(|s| Self::nodes_weight(s))
                .unwrap_or(0)
    }

    fn nodes_weight(nodes: &[Node]) -> usize {
        nodes.iter().map(Self::node_weight).sum()
    }

    fn node_has_hoisted_chrome(node: &Node) -> bool {
        match node {
            Node::Component(_) => false,
            Node::Element(element) => Self::element_has_hoisted_chrome(element),
            Node::If(if_node) => {
                if_node
                    .branches
                    .iter()
                    .any(|(_, body)| body.iter().any(Self::node_has_hoisted_chrome))
                    || if_node.otherwise.iter().any(Self::node_has_hoisted_chrome)
            }
            Node::IfLet(if_let) => {
                if_let.then.iter().any(Self::node_has_hoisted_chrome)
                    || if_let.otherwise.iter().any(Self::node_has_hoisted_chrome)
            }
            Node::Match(match_node) => match_node
                .arms
                .iter()
                .any(|arm| arm.body.iter().any(Self::node_has_hoisted_chrome)),
        }
    }

    fn element_has_hoisted_chrome(element: &Element) -> bool {
        if matches!(
            element.kind.as_str(),
            "Toolbar" | "Inspector" | "Backdrop" | "Rail"
        ) {
            return true;
        }
        element.children.iter().any(Self::node_has_hoisted_chrome)
    }

    fn outline_context_allows(&self, ctx: &Ctx) -> bool {
        self.outliner.borrow().is_some()
            && ctx.local_scope_depth == 0
            && !ctx.toolbar
            && !ctx.layers
            && ctx.snap_level == 0
            && !ctx.scroll_items
            && ctx.accordion_corner.is_none()
    }

    fn can_outline_element(&self, element: &Element, ctx: &Ctx) -> bool {
        if ctx.in_outline_root || !self.outline_context_allows(ctx) {
            return false;
        }
        if element.skeleton.is_some() {
            return false;
        }
        if !matches!(
            element.kind.as_str(),
            "ScrollView"
                | "Column"
                | "Row"
                | "Stack"
                | "Grid"
                | "Flow"
                | "Menu"
                | "Section"
                | "Card"
                | "Group"
                | "Modal"
                | "PopoverButton"
                | "Form"
        ) {
            return false;
        }
        Self::element_weight(element) >= Self::OUTLINE_ELEMENT_THRESHOLD
            && !Self::element_has_hoisted_chrome(element)
    }

    fn is_chunk_safe_sibling(&self, node: &Node, next: Option<&Node>, ctx: &Ctx) -> bool {
        if self.is_toolbar_only(node) || Self::node_has_hoisted_chrome(node) || is_side_effect(node)
        {
            return false;
        }
        if ctx.row && !ctx.flow && ctx.fold_row_spacer && bern_ir::leads_row(node, next) {
            return false;
        }
        if let Node::Element(element) = node {
            if bern_ir::lowered_list_align(element).is_some() {
                return false;
            }
            if matches!(
                element.kind.as_str(),
                "Spacer" | "Divider" | "Inspector" | "Toolbar" | "Backdrop" | "Rail"
            ) {
                return false;
            }
        }
        true
    }

    fn emit_outlined_subview(&self, emit_body: impl FnOnce(&mut Out)) -> String {
        let (sub_name, header_lines, call_args) = {
            let mut slot = self.outliner.borrow_mut();
            let state = slot.as_mut().expect("active outline state");
            state.next_id += 1;
            let sub_name = format!("{}__Sub{}", state.owner, state.next_id);
            (
                sub_name,
                state.header_lines.clone(),
                state.call_args.clone(),
            )
        };
        let mut sub = Out::default();
        sub.open(format!("private struct {sub_name}: View {{"));
        for line in &header_lines {
            sub.line(line);
        }
        sub.line("");
        sub.open("var body: some View {");
        emit_body(&mut sub);
        sub.close("}");
        sub.close("}");
        sub.line("");
        let code = sub.finish();
        if let Some(state) = self.outliner.borrow_mut().as_mut() {
            state.emitted.push(code);
        }
        format!("{sub_name}({call_args})")
    }

    /// Outlined `.svg` application icons, emitted into `BernAppIconCatalog`.
    pub fn with_app_icons(
        mut self,
        icons: Vec<(String, Vec<bern_target_api::app_icon::Contour>)>,
    ) -> Self {
        self.app_icons = icons;
        self
    }

    /// Whether `icon` needs `BernIcon` (application `.svg` or non-SF alias).
    pub(super) fn uses_custom_icon(icon: &str) -> bool {
        bern_target_api::app_icon::is_app_icon(icon) || icon == "line.2.horizontal"
    }

    fn types(&self) -> &TypeTable {
        &self.app.types
    }

    /// The platform's name in `style!`.
    fn style_platform(&self) -> &'static str {
        match self.platform {
            Platform::Macos => "macos",
            Platform::Ios => "ios",
            Platform::Tvos => "tvos",
            Platform::Watchos => "watchos",
        }
    }

    pub(super) fn emits_side_effect(&self, element: &Element) -> bool {
        match element.kind.as_str() {
            "Watch" | "Timer" => true,
            "Shortcut" => {
                if self.platform == Platform::Watchos {
                    return false;
                }
                if self.field(element, "hold").is_some() {
                    return self.platform != Platform::Tvos
                        && self.keyboard(element, "key").is_some();
                }
                if self.platform == Platform::Tvos {
                    self.remote(element, "key").is_some()
                } else {
                    self.keyboard(element, "key").is_some()
                }
            }
            _ => false,
        }
    }

    pub(super) fn split_background_effects(
        &self,
        nodes: &[Node],
        enter_sections: bool,
    ) -> (Vec<Node>, Vec<Node>) {
        let mut visual = Vec::new();
        let mut effects = Vec::new();
        for node in nodes {
            match node {
                Node::Element(element) if is_side_effect(node) => {
                    if self.emits_side_effect(element) {
                        effects.push(node.clone());
                    }
                }
                Node::Element(element) if enter_sections && element.kind == "Section" => {
                    let (sec_visual, sec_effects) =
                        self.split_background_effects(&element.children, false);
                    let mut updated = element.clone();
                    updated.children = sec_visual;
                    visual.push(Node::Element(updated));
                    effects.extend(sec_effects);
                }
                Node::If(if_node) => {
                    let mut vis_branches = Vec::with_capacity(if_node.branches.len());
                    let mut eff_branches = Vec::with_capacity(if_node.branches.len());
                    let mut any_eff = false;
                    for (cond, body) in &if_node.branches {
                        let (vis_body, eff_body) =
                            self.split_background_effects(body, enter_sections);
                        if !eff_body.is_empty() {
                            any_eff = true;
                        }
                        vis_branches.push((cond.clone(), vis_body));
                        eff_branches.push((cond.clone(), eff_body));
                    }
                    let (vis_else, eff_else) =
                        self.split_background_effects(&if_node.otherwise, enter_sections);
                    if !eff_else.is_empty() {
                        any_eff = true;
                    }
                    let any_vis =
                        vis_branches.iter().any(|(_, b)| !b.is_empty()) || !vis_else.is_empty();
                    if any_vis {
                        visual.push(Node::If(IfNode {
                            branches: vis_branches,
                            otherwise: vis_else,
                        }));
                    }
                    if any_eff {
                        effects.push(Node::If(IfNode {
                            branches: eff_branches,
                            otherwise: eff_else,
                        }));
                    }
                }
                Node::IfLet(if_let) => {
                    let (vis_then, eff_then) =
                        self.split_background_effects(&if_let.then, enter_sections);
                    let (vis_else, eff_else) =
                        self.split_background_effects(&if_let.otherwise, enter_sections);
                    if !vis_then.is_empty() || !vis_else.is_empty() {
                        visual.push(Node::IfLet(IfLetNode {
                            then: vis_then,
                            otherwise: vis_else,
                            ..if_let.clone()
                        }));
                    }
                    if !eff_then.is_empty() || !eff_else.is_empty() {
                        effects.push(Node::IfLet(IfLetNode {
                            then: eff_then,
                            otherwise: eff_else,
                            ..if_let.clone()
                        }));
                    }
                }
                Node::Match(match_node) => {
                    let mut vis_arms = Vec::with_capacity(match_node.arms.len());
                    let mut eff_arms = Vec::with_capacity(match_node.arms.len());
                    let mut any_eff = false;
                    let mut any_vis = false;
                    for arm in &match_node.arms {
                        let (vis_body, eff_body) =
                            self.split_background_effects(&arm.body, enter_sections);
                        if !vis_body.is_empty() {
                            any_vis = true;
                        }
                        if !eff_body.is_empty() {
                            any_eff = true;
                        }
                        vis_arms.push(MatchArm {
                            variant: arm.variant,
                            bindings: arm.bindings.clone(),
                            body: vis_body,
                        });
                        eff_arms.push(MatchArm {
                            variant: arm.variant,
                            bindings: arm.bindings.clone(),
                            body: eff_body,
                        });
                    }
                    if any_vis {
                        visual.push(Node::Match(MatchNode {
                            value: match_node.value.clone(),
                            enum_name: match_node.enum_name.clone(),
                            arms: vis_arms,
                        }));
                    }
                    if any_eff {
                        effects.push(Node::Match(MatchNode {
                            value: match_node.value.clone(),
                            enum_name: match_node.enum_name.clone(),
                            arms: eff_arms,
                        }));
                    }
                }
                _ => visual.push(node.clone()),
            }
        }
        (visual, effects)
    }

    pub(super) fn emit_background_effect_tree(&self, out: &mut Out, effects: &[Node]) {
        if effects.is_empty() {
            return;
        }
        out.open(".background {");
        self.emit_effect_nodes(out, effects);
        out.close("}");
    }

    fn emit_effect_nodes(&self, out: &mut Out, nodes: &[Node]) {
        if nodes.is_empty() {
            out.line("SwiftUI.EmptyView()");
            return;
        }
        for node in nodes {
            match node {
                Node::Element(element) => match element.kind.as_str() {
                    "Watch" => self.watch(out, element),
                    "Timer" => self.timer(out, element),
                    "Shortcut" => self.key_shortcut(out, element),
                    _ => {}
                },
                Node::If(if_node) => {
                    for (index, (condition, body)) in if_node.branches.iter().enumerate() {
                        let keyword = if index == 0 { "if" } else { "} else if" };
                        if index == 0 {
                            out.open(format!("{keyword} {} {{", self.expr(condition)));
                        } else {
                            out.indent -= 1;
                            out.open(format!("{keyword} {} {{", self.expr(condition)));
                        }
                        self.emit_effect_nodes(out, body);
                    }
                    if !if_node.otherwise.is_empty() {
                        out.indent -= 1;
                        out.open("} else {");
                        self.emit_effect_nodes(out, &if_node.otherwise);
                    }
                    out.close("}");
                }
                Node::IfLet(if_let) => {
                    out.open(format!(
                        "if let {} = {} {{",
                        member(&if_let.var),
                        self.expr(&if_let.value)
                    ));
                    self.emit_effect_nodes(out, &if_let.then);
                    if !if_let.otherwise.is_empty() {
                        out.indent -= 1;
                        out.open("} else {");
                        self.emit_effect_nodes(out, &if_let.otherwise);
                    }
                    out.close("}");
                }
                Node::Match(match_node) => {
                    let def = self.types().enum_def(&match_node.enum_name).expect("enum");
                    out.open(format!("switch {} {{", self.expr(&match_node.value)));
                    for arm in &match_node.arms {
                        out.open(format!("{}:", case_pattern(def, arm)));
                        self.emit_effect_nodes(out, &arm.body);
                        out.indent -= 1;
                    }
                    out.close("}");
                }
                _ => {}
            }
        }
    }

    pub(super) fn is_guaranteed_single_view(&self, node: &Node) -> bool {
        let Node::Element(element) = node else {
            return false;
        };
        !is_side_effect(node)
            && !is_pointer_event(node)
            && !self.is_toolbar_only(node)
            && bern_ir::lowered_list_align(element).is_none()
            && !matches!(
                element.kind.as_str(),
                "Inspector"
                    | "ForEach"
                    | "List"
                    | "Query"
                    | "Modal"
                    | "BottomSheet"
                    | "Alert"
                    | "Popover"
                    | "Toast"
                    | "Detail"
                    | "DetailFooter"
                    | "Destination"
                    | "Tab"
                    | "Sidebar"
                    | "SidebarItem"
                    | "Toolbar"
                    | "WindowSet"
                    | "Window"
                    | "Layout"
                    | "MenuItem"
                    | "AlertAction"
                    | "MenuBar"
                    | "StatusItem"
                    | "TableColumn"
                    | "TableMenu"
                    | "ContextMenu"
                    | "DoubleTap"
                    | "WheelUp"
                    | "WheelDown"
                    | "Hover"
                    | "OnCommit"
            )
    }

    pub(super) fn emit_modifier_effects(&self, out: &mut Out, effects: &[&Element]) {
        for element in effects {
            match element.kind.as_str() {
                "Watch" => {
                    let value = element
                        .expr("value")
                        .map(|e| self.expr(e))
                        .unwrap_or_else(|| "0".into());
                    let action = self.action(element.action.as_ref().expect("watch action"));
                    out.line(format!(
                        ".onChange(of: {value}, initial: true) {{ {action} }}"
                    ));
                }
                "Timer" => {
                    let enabled = element
                        .expr("enabled")
                        .map(|e| self.expr(e))
                        .unwrap_or_else(|| "true".into());
                    let action = self.action(element.action.as_ref().expect("timer action"));
                    out.line(format!(
                        ".modifier(BernTimerModifier(interval: {}, enabled: {enabled}) {{ {action} }})",
                        double(element.number("interval").unwrap_or(1.0))
                    ));
                }
                _ => {}
            }
        }
    }

    /// The style of a control from `style!`, if any.
    fn style_of(&self, element: &Element) -> Option<crate::style::Resolved> {
        crate::style::resolve(
            self.app,
            self.style_platform(),
            &element.kind,
            element.keyword("variant"),
        )
    }

    fn nodes(&self, out: &mut Out, nodes: &[Node], ctx: &Ctx) {
        // Pointer events are modifiers of the element they stand in, not
        // views among its content.
        if nodes.iter().any(is_pointer_event) {
            let content: Vec<Node> = nodes
                .iter()
                .filter(|node| !is_pointer_event(node))
                .cloned()
                .collect();
            return self.nodes(out, &content, ctx);
        }
        // In structural sibling lists (`If`/`Match` branches and component
        // bodies that may sit inside a SwiftUI `Form` or `Section`), attach
        // `Watch`/`Timer` directly to a single guaranteed non-empty concrete
        // sibling view rather than emitting `Color.clear` rows or wrapping a
        // multi-child/empty `SwiftUI.Group` (whose modifiers distribute 0 or N
        // times).
        let mut attached_effects: Vec<&Element> = Vec::new();
        let mut host_visual_index: Option<usize> = None;
        let filtered_nodes: Vec<Node>;
        let active_nodes: &[Node] =
            if !ctx.layers && ctx.snap_level == 0 && nodes.iter().any(is_modifier_effect) {
                let mut visual = Vec::new();
                let mut effects = Vec::new();
                for node in nodes {
                    if let Node::Element(element) = node
                        && is_modifier_effect(node)
                    {
                        effects.push(element);
                    } else {
                        visual.push(node.clone());
                    }
                }
                if let Some(host_idx) = visual
                    .iter()
                    .position(|node| self.is_guaranteed_single_view(node))
                    && !effects.is_empty()
                {
                    attached_effects = effects;
                    host_visual_index = Some(host_idx);
                    filtered_nodes = visual;
                    &filtered_nodes
                } else {
                    nodes
                }
            } else {
                nodes
            };
        let mut emitted = false;
        let inner = (ctx.snap_level > 0).then(|| Ctx {
            snap_level: ctx.snap_level - 1,
            ..ctx.clone()
        });
        let can_chunk = !ctx.in_chunk_root
            && !ctx.in_fixed_grid_cells
            && attached_effects.is_empty()
            && self.outline_context_allows(ctx)
            && active_nodes.len() >= Self::OUTLINE_CHUNK_MIN_NODES
            && Self::nodes_weight(active_nodes) >= Self::OUTLINE_CHUNK_MIN_WEIGHT;
        let mut spacer_taken = false;
        let mut index = 0usize;
        while index < active_nodes.len() {
            if std::mem::take(&mut spacer_taken) {
                index += 1;
                continue;
            }
            if can_chunk
                && self.is_chunk_safe_sibling(
                    &active_nodes[index],
                    active_nodes.get(index + 1),
                    ctx,
                )
            {
                let mut run_end = index + 1;
                while run_end < active_nodes.len()
                    && self.is_chunk_safe_sibling(
                        &active_nodes[run_end],
                        active_nodes.get(run_end + 1),
                        ctx,
                    )
                {
                    run_end += 1;
                }
                let run = &active_nodes[index..run_end];
                if run.len() >= Self::OUTLINE_CHUNK_MIN_NODES
                    && Self::nodes_weight(run) >= Self::OUTLINE_CHUNK_MIN_WEIGHT
                {
                    let mut chunk_start = 0usize;
                    while chunk_start < run.len() {
                        let mut chunk_end = chunk_start;
                        let mut weight = 0usize;
                        while chunk_end < run.len() {
                            let w = Self::node_weight(&run[chunk_end]);
                            if chunk_end > chunk_start
                                && weight + w > Self::OUTLINE_CHUNK_TARGET_WEIGHT
                            {
                                break;
                            }
                            weight += w;
                            chunk_end += 1;
                        }
                        let chunk = &run[chunk_start..chunk_end];
                        if chunk.len() >= 2 {
                            let chunk_ctx = Ctx {
                                in_outline_root: false,
                                in_chunk_root: true,
                                ..ctx.clone()
                            };
                            let call = self.emit_outlined_subview(|sub| {
                                self.nodes(sub, chunk, &chunk_ctx);
                            });
                            out.line(call);
                        } else {
                            let single_ctx = Ctx {
                                in_outline_root: false,
                                in_chunk_root: false,
                                ..ctx.clone()
                            };
                            self.node(out, &chunk[0], &single_ctx);
                        }
                        emitted = true;
                        chunk_start = chunk_end;
                    }
                    index = run_end;
                    continue;
                }
            }
            let node = &active_nodes[index];
            // A list lowered to a lazy column is its rows, built by the
            // lazy stack the column becomes (`bern_ir::lower_lists`).
            if let Node::Element(element) = node
                && bern_ir::lowered_list_align(element).is_some()
            {
                self.nodes(out, &element.children, ctx);
                emitted = true;
                index += 1;
                continue;
            }
            // Toolbars and side panels attach to their container.
            if self.is_toolbar_only(node)
                || matches!(node, Node::Element(element) if element.kind == "Inspector")
            {
                index += 1;
                continue;
            }
            // SwiftUI draws a layer it is taking away behind the others
            // unless the layer has its own place: a sheet sliding out would
            // be hidden at once by the page it uncovers.
            if ctx.layers {
                out.open("SwiftUI.Group {");
                self.node(
                    out,
                    node,
                    &Ctx {
                        layers: false,
                        in_outline_root: false,
                        in_chunk_root: false,
                        ..ctx.clone()
                    },
                );
                out.close("}");
                out.line(format!(".zIndex({index}.0)"));
                emitted = true;
                index += 1;
                continue;
            }
            // The words that lead a row take the spacer's room: the row
            // keeps the controls after them as wide as they want, and the
            // words wrap in what is left instead of squeezing them.
            if ctx.row
                && !ctx.flow
                && ctx.snap_level == 0
                && ctx.fold_row_spacer
                && bern_ir::leads_row(node, active_nodes.get(index + 1))
            {
                out.open("SwiftUI.Group {");
                self.node(out, node, ctx);
                out.close("}");
                out.line(".frame(maxWidth: .infinity, alignment: .leading)");
                if host_visual_index == Some(index) {
                    self.emit_modifier_effects(out, &attached_effects);
                }
                spacer_taken = true;
                emitted = true;
                index += 1;
                continue;
            }
            match (&inner, ctx.snap_level) {
                // A repetition's items are measured one by one: a modifier
                // around the whole repetition would stack them as one view.
                (Some(_), 1) if matches!(node, Node::Element(element) if element.kind == "ForEach") => {
                    self.node(out, node, ctx)
                }
                // Items of a scroll view that rests them at its center.
                (Some(inner), 1) => {
                    out.open("SwiftUI.Group {");
                    self.node(out, node, inner);
                    out.close("}");
                    out.line(".bernSnapItem()");
                }
                (Some(inner), _) => self.node(out, node, inner),
                (None, _) => self.node(out, node, ctx),
            }
            if host_visual_index == Some(index) {
                self.emit_modifier_effects(out, &attached_effects);
            }
            emitted = true;
            index += 1;
        }
        if !emitted {
            out.line("SwiftUI.EmptyView()");
        }
    }

    fn node(&self, out: &mut Out, node: &Node, ctx: &Ctx) {
        if let Node::Element(element) = node
            && element.kind == "Query"
        {
            self.query_scope(out, element, ctx);
            let query_ctx = Ctx {
                local_scope_depth: ctx.local_scope_depth + 1,
                ..ctx.clone()
            };
            self.node_view(out, node, &query_ctx);
            out.close("}");
        } else {
            self.node_view(out, node, ctx);
        }
    }

    fn node_view(&self, out: &mut Out, node: &Node, ctx: &Ctx) {
        if let Some(corner) = &ctx.accordion_corner
            && (matches!(node, Node::Component(_))
                || matches!(node, Node::Element(element) if element.kind != "ForEach"))
        {
            if let Node::Component(reference) = node
                && self.app.has_query_presentation_root(node)
            {
                // Forward the cell to the emitted presentation. A GeometryReader
                // wrapped around an absent component root would still take a slot.
                out.line(self.component_call_with_corner(reference, Some(corner)));
                return;
            }
            out.open(format!("BernAccordionCell(corner: {corner}) {{"));
            self.node_view(
                out,
                node,
                &Ctx {
                    accordion_corner: None,
                    ..ctx.clone()
                },
            );
            out.close("}");
            return;
        }
        match node {
            Node::Element(element) => {
                // Written in the window itself, the element takes the
                // window's room; what it holds does not.
                let window = ctx.window.then(|| window_frame(element)).flatten();
                let outer;
                let ctx = if ctx.window {
                    outer = Ctx {
                        window: false,
                        ..ctx.clone()
                    };
                    &outer
                } else {
                    ctx
                };
                let inside;
                let ctx = if ctx.row
                    && element.kind != "ForEach"
                    && element.kind != "Spacer"
                    && element.kind != "Divider"
                {
                    inside = Ctx {
                        row: false,
                        flow: ctx.flow && element.kind == "Picker",
                        ..ctx.clone()
                    };
                    &inside
                } else {
                    ctx
                };
                // Elements with `skeleton: <bool>` swap to their compile-time
                // projected skeleton after an anti-flicker delay.
                if element.kind != "Query"
                    && let (Some(active), Some(skeleton_nodes)) =
                        (element.expr("skeleton"), &element.skeleton)
                {
                    let mut real = element.clone();
                    real.props.remove("skeleton");
                    real.props.remove("skeleton_count");
                    real.skeleton = None;
                    let active_expr = self.expr(active);
                    out.open(format!(
                        "BernSkeletonHost(active: {active_expr}, loadingLabel: BernText.string(\"bern.query.loading\")) {{"
                    ));
                    self.nodes(out, skeleton_nodes, ctx);
                    out.close("} content: {");
                    out.indent += 1;
                    self.node_view(out, &Node::Element(real), ctx);
                    out.close("}");
                    self.placement(out, element);
                    if let Some(frame) = window {
                        out.line(frame);
                    }
                    return;
                }
                // A staggering container's children take turns appearing.
                let stagger = element.number("stagger");
                if let Some(step) = stagger {
                    out.open(format!("BernStaggerScope(step: {}) {{", double(step)));
                }
                let element_ctx = Ctx {
                    appearance: element
                        .keyword("appearance")
                        .map(str::to_owned)
                        .or_else(|| ctx.appearance.clone()),
                    in_outline_root: false,
                    in_chunk_root: false,
                    in_fixed_grid_cells: false,
                    ..ctx.clone()
                };
                if self.can_outline_element(element, ctx) {
                    let call = self.emit_outlined_subview(|sub| {
                        self.element(sub, element, &element_ctx);
                    });
                    out.line(call);
                } else {
                    self.element(out, element, &element_ctx);
                }
                if element.kind != "Modal" {
                    self.motion_modifiers(out, element);
                }
                if element.kind != "SplitView" {
                    self.inspector(out, &element.children, ctx);
                }
                if stagger.is_some() {
                    out.close("}");
                }
                self.placement(out, element);
                if let Some(frame) = window {
                    out.line(frame);
                }
            }
            Node::Component(reference) => {
                let component = self.app.component(&reference.component).expect("component");
                out.line(self.component_call(reference));
                // A component written in the window takes the window's room
                // as its body would.
                if ctx.window
                    && let Some(frame) = self.window_body(&component.body)
                {
                    out.line(frame);
                }
            }
            Node::If(node) => self.if_node(out, node, ctx),
            Node::IfLet(node) => self.if_let(out, node, ctx),
            Node::Match(node) => self.match_node(out, node, ctx),
        }
    }

    /// Values are passed explicitly; engines, sessions and windows come from
    /// the environment for views and container modifiers alike.
    fn component_call(&self, reference: &ComponentRef) -> String {
        self.component_call_with_corner(reference, None)
    }

    fn component_call_with_corner(&self, reference: &ComponentRef, corner: Option<&str>) -> String {
        let component = self.app.component(&reference.component).expect("component");
        let mut args: Vec<_> = component
            .params
            .iter()
            .filter_map(|param| match &param.kind {
                ParamKind::Value { .. } => reference
                    .args
                    .iter()
                    .find(|(name, _)| *name == param.name)
                    .and_then(|(_, arg)| match arg {
                        ComponentArg::Value { expr } => {
                            Some(format!("{}: {}", label(&param.name), self.expr(expr)))
                        }
                        _ => None,
                    }),
                _ => None,
            })
            .collect();
        if let Some(corner) = corner {
            args.push(format!("__bernCellCorner: {corner}"));
        }
        format!("{}({})", names::component(&component.name), args.join(", "))
    }

    fn if_node(&self, out: &mut Out, node: &IfNode, ctx: &Ctx) {
        // Branches whose elements move animate the change of condition.
        let motion = node
            .branches
            .iter()
            .map(|(_, body)| body)
            .chain(std::iter::once(&node.otherwise))
            .find_map(|body| self.children_motion(body));
        if motion.is_some() {
            out.open("SwiftUI.Group {");
        }
        for (index, (condition, body)) in node.branches.iter().enumerate() {
            let keyword = if index == 0 { "if" } else { "} else if" };
            if index == 0 {
                out.open(format!("{keyword} {} {{", self.expr(condition)));
            } else {
                out.indent -= 1;
                out.open(format!("{keyword} {} {{", self.expr(condition)));
            }
            self.nodes(out, body, ctx);
        }
        if !node.otherwise.is_empty() {
            out.indent -= 1;
            out.open("} else {");
            self.nodes(out, &node.otherwise, ctx);
        }
        out.close("}");
        if let Some(motion) = motion {
            out.close("}");
            let conditions: Vec<String> = node
                .branches
                .iter()
                .map(|(condition, _)| self.expr(condition))
                .collect();
            out.line(format!(
                ".animation({motion}.animation, value: [{}])",
                conditions.join(", ")
            ));
        }
    }

    fn if_let(&self, out: &mut Out, node: &IfLetNode, ctx: &Ctx) {
        out.open(format!(
            "if let {} = {} {{",
            member(&node.var),
            self.expr(&node.value)
        ));
        let then_ctx = Ctx {
            local_scope_depth: ctx.local_scope_depth + 1,
            in_outline_root: false,
            in_chunk_root: false,
            ..ctx.clone()
        };
        self.nodes(out, &node.then, &then_ctx);
        if !node.otherwise.is_empty() {
            out.indent -= 1;
            out.open("} else {");
            let else_ctx = Ctx {
                in_outline_root: false,
                in_chunk_root: false,
                ..ctx.clone()
            };
            self.nodes(out, &node.otherwise, &else_ctx);
        }
        out.close("}");
    }

    fn match_node(&self, out: &mut Out, node: &MatchNode, ctx: &Ctx) {
        let def = self.types().enum_def(&node.enum_name).expect("enum");
        // Like an if branch, a matched page needs an animated transaction
        // when its discriminator changes; a transition alone is inert.
        let motion = node
            .arms
            .iter()
            .find_map(|arm| self.children_motion(&arm.body));
        if motion.is_some() {
            out.open("SwiftUI.Group {");
        }
        out.open(format!("switch {} {{", self.expr(&node.value)));
        for arm in &node.arms {
            out.open(format!("{}:", case_pattern(def, arm)));
            let arm_ctx = Ctx {
                local_scope_depth: ctx.local_scope_depth + u32::from(!arm.bindings.is_empty()),
                in_outline_root: false,
                in_chunk_root: false,
                ..ctx.clone()
            };
            self.nodes(out, &arm.body, &arm_ctx);
            out.indent -= 1;
        }
        out.close("}");
        if let Some(motion) = motion {
            out.close("}");
            out.line(format!(
                ".animation({motion}.animation, value: {})",
                self.expr(&node.value)
            ));
        }
    }

    fn element(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        match element.kind.as_str() {
            "Text" => self.text_view(out, element),
            "Canvas" => self.canvas(out, element),
            "Rail" => self.rail(out, element, ctx),
            "PopoverButton" => self.popover_button(out, element, ctx),
            "ControlGroup" => self.control_group(out, element, ctx),
            "SplitButton" => self.split_button(out, element, ctx),
            "Toast" => self.toast(out, element),
            "Label" => self.label_view(out, element),
            "Search" if element.keyword("style") == Some("palette") => {
                self.search_palette(out, element, ctx)
            }
            "Search" => self.page_search(out, element, ctx),
            "SearchItem" => self.search_item(out, element, ctx),
            "Button" | "IconButton" => {
                self.button(out, element, ctx);
                self.context_menu(out, element, ctx);
                if let Some(events) = self.pointer_modifier(element, false) {
                    out.line(format!(".modifier({events})"));
                }
            }
            "Drop" => self.drop_zone(out, element, ctx),
            "TextInput" => self.text_input(out, element, ctx),
            "FocusRegion" => {
                out.open("SwiftUI.Group {");
                self.nodes(out, &element.children, ctx);
                out.close("}");
                out.line(".modifier(BernFocusRegion())");
            }
            "WindowDragArea" => {
                out.open("SwiftUI.Group {");
                self.nodes(out, &element.children, ctx);
                out.close("}");
                out.line(".modifier(BernWindowDragArea())");
            }
            "Switch" => self.switch(out, element, ctx),
            "Slider" => self.slider(out, element, ctx),
            "NumberInput" => self.number_input(out, element, ctx),
            "DatePicker" => self.date_picker(out, element, ctx),
            "TimePicker" => self.time_picker(out, element, ctx),
            "ColorPicker" => self.color_picker(out, element, ctx),
            "Tooltip" => self.tooltip(out, element, ctx),
            "Banner" => self.banner(out, element, ctx),
            "Disclosure" => self.disclosure(out, element, ctx),
            "Alert" => self.alert(out, element, ctx),
            "EmptyState" => self.empty_state(out, element, ctx),
            "Badge" => self.badge(out, element),
            "Avatar" => self.avatar(out, element),
            "TreeView" => self.tree_view(out, element, ctx),
            "SplitPane" => self.split_pane(out, element, ctx),
            "Reorderable" => self.reorderable(out, element, ctx),
            "BottomSheet" => self.bottom_sheet(out, element, ctx),
            "Refreshable" => self.refreshable(out, element, ctx),
            "Video" => self.video(out, element, ctx),
            "NativeView" => self.native_view(out, element, ctx),
            "Query" => self.query(out, element, ctx),
            "Picker" => self.picker(out, element, ctx),
            "Form" => self.form(out, element, ctx),
            "Section" => self.section(out, element, ctx),
            "Column" | "Row" => self.column_or_row(out, element, ctx),
            "Accordion" => self.accordion(out, element, ctx),
            "Grid" => self.grid(out, element, ctx),
            "Marquee" => self.marquee(out, element, ctx),
            "ScaleBox" => self.scale_box(out, element, ctx),
            "Positioned" => self.positioned(out, element, ctx),
            "Modal" => self.modal(out, element, ctx),
            "Flow" => self.flow(out, element, ctx),
            "Timer" => self.timer(out, element),
            "Watch" => self.watch(out, element),
            "Shortcut" => self.key_shortcut(out, element),
            "ShortcutInput" => self.shortcut_input(out, element, ctx),
            "CommandItem" => self.command_item(out, element, ctx),
            "CommandMenu" => self.submenu(out, element, ctx),
            "Stack" => self.stack(out, element, ctx),
            "Svg" => self.svg(out, element),
            "WebPage" => self.web_page(out, element),
            "Image" => self.image(out, element, ctx),
            "Skeleton" => self.skeleton_view(out, element),
            "Progress" => self.progress(out, element),
            // A spacer shrinks to nothing, as on the other targets, not to
            // the system's gap (8 points on macOS, 60 on tvOS).
            "Spacer" if ctx.row => {
                out.line("SwiftUI.Spacer(minLength: 0)");
                out.line(".layoutValue(key: BernRowSpacer.self, value: true)");
            }
            "Spacer" => out.line("SwiftUI.Spacer(minLength: 0)"),
            // The traffic lights and the room after them (leading edge only):
            // macOS reserves 84 pt; iPadOS reserves the window controls'
            // leading inset while in windowed / multi-window mode. Trailing
            // caption buttons belong to Windows; iPhone, tvOS, and watchOS have none.
            "WindowButtons" if element.keyword("edge") != Some("trailing") => {
                out.line("#if os(macOS)");
                out.line("SwiftUI.Color.clear.frame(width: 84, height: 1)");
                out.line("#elseif os(iOS)");
                out.open("if bernWindow.platform.windowControlsLeadingInset > 0 {");
                out.line(
                    "SwiftUI.Color.clear.frame(width: bernWindow.platform.windowControlsLeadingInset, height: 1)",
                );
                out.close("}");
                out.line("#endif");
            }
            "WindowButtons" => {}
            // Only a stack along the row sets a divider upright.
            "Divider" if ctx.row => {
                out.open("SwiftUI.HStack(spacing: 0) {");
                out.line("SwiftUI.Divider()");
                out.close("}");
                out.line(".layoutValue(key: BernRowDivider.self, value: true)");
            }
            "Divider" => out.line("SwiftUI.Divider()"),
            "ScrollView" => self.scroll_view(out, element, ctx),
            "Pinch" | "Swipe" => self.gesture(out, element, ctx),
            "ScreenBrightness" => out.line(format!(
                "BernScreenBrightness(value: {}, available: {})",
                self.binding_of(&self.field(element, "value").expect("brightness field")),
                self.binding_of(
                    &self
                        .field(element, "available")
                        .expect("availability field")
                ),
            )),
            "SplitView" => self.split_view(out, element, ctx),
            "Navigation" => self.navigation(out, element, ctx),
            "NavLink" => self.nav_link(out, element, ctx),
            "List" | "ForEach" => self.list(out, element, ctx),
            "PreviewList" => self.preview_list(out, element, ctx),
            "Tabs" => self.tabs(out, element, ctx),
            "Adaptive" => self.adaptive(out, element, ctx),
            "Menu" => self.menu(out, element, ctx),
            "Table" => self.table(out, element, ctx),
            "LanguagePicker" => self.language_picker(out, element, ctx),
            "Detail" | "DetailFooter" | "Destination" | "Tab" | "Sidebar" | "SidebarItem"
            | "Toolbar" | "WindowSet" | "Window" | "Layout" | "MenuItem" | "AlertAction"
            | "MenuBar" | "StatusItem" | "TableColumn" | "TableMenu" | "ContextMenu"
            | "DoubleTap" | "WheelUp" | "WheelDown" | "Hover" | "OnCommit" => {
                // Realized by their parents.
            }
            other => out.line(format!("SwiftUI.EmptyView() // unsupported {other}")),
        }
        // A button arbitrates its own taps; a positioned layer takes its
        // events before it moves to its place.
        if !matches!(element.kind.as_str(), "Button" | "Positioned")
            && bern_ir::spec::POINTER_OWNERS.contains(&element.kind.as_str())
        {
            self.pointer_events(out, element, ctx);
        }
    }
}

pub(super) fn is_pointer_event(node: &Node) -> bool {
    matches!(node, Node::Element(event) if bern_ir::spec::POINTER_EVENTS.contains(&event.kind.as_str()))
}

pub(super) fn is_side_effect(node: &Node) -> bool {
    matches!(node, Node::Element(element) if matches!(element.kind.as_str(), "Watch" | "Timer" | "Shortcut"))
}

pub(super) fn is_modifier_effect(node: &Node) -> bool {
    matches!(node, Node::Element(element) if matches!(element.kind.as_str(), "Watch" | "Timer"))
}

/// `case .variant(let a, _)` for one arm of a `match`, or `default`.
pub(super) fn case_pattern(def: &EnumDef, arm: &MatchArm) -> String {
    let Some(index) = arm.variant else {
        return "default".into();
    };
    let variant = &def.variants[index as usize];
    if variant.fields.is_empty() {
        return format!("case .{}", case(&variant.name));
    }
    let patterns: Vec<_> = (0..variant.fields.len())
        .map(|field| {
            arm.bindings
                .iter()
                .find(|binding| binding.field == field)
                .map(|binding| format!("let {}", member(&binding.name)))
                .unwrap_or_else(|| "_".into())
        })
        .collect();
    format!("case .{}({})", case(&variant.name), patterns.join(", "))
}
