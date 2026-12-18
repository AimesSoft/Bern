//! Kotlin generation: schema types, engine state, session drafts, one
//! composable per component and per window, and the activity.

mod app;
mod content;
mod controls;
mod drawing;
mod expr;
mod layout;
mod motion;
pub mod native;
mod navigation;
mod pointer;
mod table;
mod toolbar;
mod values;
mod windows;

use crate::names::{self, double, float, member, string, value_type};
use bern_ir::{
    Application, ComponentArg, Element, IfLetNode, IfNode, MatchArm, MatchNode, Node, ParamKind,
};
use bern_protocol::{EnumDef, TypeTable};
use layout::window_box;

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

    pub fn close_open(&mut self, text: impl AsRef<str>) {
        self.indent = self.indent.saturating_sub(1);
        self.line(text);
        self.indent += 1;
    }

    pub fn finish(self) -> String {
        let mut text = self.lines.join("\n");
        text.push('\n');
        text
    }
}

/// The layout a generated statement sits in, which decides whether
/// `Spacer` can take the free space.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Scope {
    #[default]
    Other,
    Column,
    Row,
    /// The items of a `Flow`: a `FlowRow`, where a spacer takes the rest
    /// of its line and a chip picker's chips are items.
    Flow,
}

/// What a composable body can refer to while generating.
#[derive(Clone, Default)]
struct Ctx {
    component: String,
    /// Kotlin expression appended to control targets inside rows.
    key: Option<String>,
    /// The enclosing navigation path session field.
    path: Option<String>,
    scope: Scope,
    /// Inside a branch whose condition animates its appearing and
    /// disappearing.
    animated: bool,
    /// Inside a scroll view that rests on its items or follows a
    /// position: the first repetition's items report where they are.
    scroll_items: bool,
    /// The nodes are direct children of a container that declares
    /// `stagger`, or the root of a component, which may be one: those that
    /// appear take turns on the clock in `LocalBernStagger`.
    stagger: bool,
    /// The nodes are layers of a `Stack`, which aligns them this way.
    layer: bool,
    layer_align: &'static str,
    /// Among the layers, some besides unsized canvases and rails give the
    /// stack its size, so those backdrops can take it.
    sized_layers: bool,
    /// The nodes are direct children of `Row(align: baseline)`: each
    /// lines up on its first baseline.
    baseline: bool,
    /// A call-site modifier forwarded to the presentation, not its owner.
    query_modifier: Option<&'static str>,
    /// Several spacers must keep their equal shares of the row.
    fold_row_spacer: bool,
    /// The nodes are direct children of a row of a given height, aligned
    /// this way: text taller than the row keeps its height and overflows
    /// by that alignment, as on the other targets.
    overflow: Option<&'static str>,
    /// The nodes are the content of a vertical scroll view, whose height
    /// has no end: none of them can share it by weight.
    scroll_content: bool,
    /// The nodes are written directly in a window, or through a condition
    /// there: a column spans the window's width and a stack fills it.
    window: bool,
}

impl Ctx {
    fn within(&self, scope: Scope) -> Ctx {
        Ctx {
            scope,
            scroll_content: false,
            ..self.clone()
        }
    }
}

pub struct Generator<'a> {
    app: &'a Application,
    package: std::cell::RefCell<String>,
    multicast: bool,
    watch: bool,
    /// Whether a container anywhere declares `stagger`. Only then do the
    /// children of containers and the roots of components take part in
    /// the turns.
    staggers: bool,
}

impl<'a> Generator<'a> {
    pub fn new(app: &'a Application) -> Self {
        let mut staggers = false;
        let mut find = |node: &Node| {
            staggers |= matches!(node, Node::Element(element) if element.prop("stagger").is_some())
        };
        for component in &app.components {
            component.body.walk(&mut find);
        }
        for window in &app.windows.windows {
            window.content.walk(&mut find);
        }
        Self {
            app,
            package: std::cell::RefCell::new(String::new()),
            staggers,
            multicast: false,
            watch: false,
        }
    }

    /// Generate for Wear OS (`ComposeWearos`).
    pub fn with_watch(mut self, watch: bool) -> Self {
        self.watch = watch;
        self
    }

    /// Hold Android's Wi-Fi multicast filter open while the activity is visible.
    pub fn with_multicast(mut self, enabled: bool) -> Self {
        self.multicast = enabled;
        self
    }

    fn platform(&self) -> &'static str {
        if self.watch { "wearos" } else { PLATFORM }
    }

    fn types(&self) -> &TypeTable {
        &self.app.types
    }

    /// The style of a control from `style!`, if any.
    fn style_of(&self, element: &Element) -> Option<crate::style::Resolved> {
        crate::style::resolve(
            self.app,
            self.platform(),
            &element.kind,
            element.keyword("variant"),
        )
    }

    /// `, style = BernStyles.x` for a styled control.
    fn style_arg(&self, element: &Element) -> String {
        self.style_of(element)
            .map(|style| format!(", style = BernStyles.{}", style.name))
            .unwrap_or_default()
    }

    fn nodes(&self, out: &mut Out, nodes: &[Node], ctx: &Ctx) {
        let mut spacer_taken = false;
        for (index, node) in nodes.iter().enumerate() {
            if std::mem::take(&mut spacer_taken) {
                continue;
            }
            // The words that lead a row take the spacer's room: the row
            // measures the controls after them first, and the words wrap
            // in what is left instead of pushing them out.
            if ctx.scope == Scope::Row
                && !ctx.baseline
                && ctx.fold_row_spacer
                && bern_ir::leads_row(node, nodes.get(index + 1))
            {
                out.open("Box(Modifier.weight(1f)) {");
                self.node(out, node, &ctx.within(Scope::Other));
                out.close("}");
                spacer_taken = true;
                continue;
            }
            self.node(out, node, ctx);
        }
    }

    fn node(&self, out: &mut Out, node: &Node, ctx: &Ctx) {
        if let Node::Element(element) = node
            && element.kind == "Query"
        {
            self.query_scope(out, element, ctx);
            self.node_view(
                out,
                node,
                &Ctx {
                    query_modifier: None,
                    ..ctx.clone()
                },
            );
            out.close("}");
        } else {
            self.node_view(out, node, ctx);
        }
    }

    fn node_view(&self, out: &mut Out, node: &Node, ctx: &Ctx) {
        match node {
            Node::Element(element) => {
                if element.kind != "Query"
                    && let (Some(active), Some(skeleton_nodes)) =
                        (element.expr("skeleton"), &element.skeleton)
                {
                    let mut real = element.clone();
                    real.props.remove("skeleton");
                    real.props.remove("skeleton_count");
                    real.skeleton = None;
                    let wrapped = element.kind != "ForEach" && skeleton_nodes.len() == 1;
                    let active_expr = self.expr(active);
                    let window = ctx.window.then(|| window_box(element)).flatten();
                    if let Some(open) = &window {
                        out.open(open);
                    }
                    let placement = self.placement(element);
                    if let Some(place) = &placement {
                        out.open(format!("BernPlace({place}) {{"));
                    }
                    let inner_ctx = if wrapped {
                        Ctx {
                            window: false,
                            scope: Scope::Other,
                            ..ctx.clone()
                        }
                    } else {
                        Ctx {
                            window: false,
                            ..ctx.clone()
                        }
                    };
                    let skeleton_flex = if wrapped {
                        self.element_flex(&real, ctx)
                    } else {
                        String::new()
                    };
                    let skeleton_modifier = if skeleton_flex.is_empty() {
                        String::new()
                    } else {
                        format!(", modifier = Modifier{skeleton_flex}")
                    };
                    out.open(format!(
                        "BernSkeletonHost(active = {active_expr}, loadingLabel = BernText.string(\"bern.query.loading\"), wrapped = {wrapped}{skeleton_modifier}, skeleton = {{"
                    ));
                    self.nodes(out, skeleton_nodes, &inner_ctx);
                    out.close("}) {");
                    out.indent += 1;
                    self.node_view(out, &Node::Element(real), &inner_ctx);
                    out.close("}");
                    if placement.is_some() {
                        out.close("}");
                    }
                    if window.is_some() {
                        out.close("}");
                    }
                    return;
                }
                // Written in the window itself, the element takes the
                // window's room; what it holds does not.
                let window = ctx.window.then(|| window_box(element)).flatten();
                if let Some(open) = &window {
                    out.open(open);
                }
                // What the place the element stands in says about it ends
                // here; its own children start afresh. A repetition adds no
                // layout: its rows stand where it does.
                let repeats = element.kind == "ForEach";
                // In a row lined up on its baseline, each unweighted child is;
                // a yielding unweighted child also tells `BernRow` its words
                // can give way before controls do.
                let baseline = ctx.baseline
                    && !repeats
                    && element.kind != "Divider"
                    && !self.element_weighted_in_row(element);
                let yields = ctx.scope == Scope::Row
                    && !repeats
                    && self.element_yields_width(element, &mut std::collections::HashSet::new());
                let ellipsizes = yields
                    && self
                        .element_ellipsizes_width(element, &mut std::collections::HashSet::new());
                let row_box = match (baseline, yields, ellipsizes) {
                    (true, true, true) => {
                        Some("Box(Modifier.alignByBaseline().bernRowYields(ellipsizes = true)) {")
                    }
                    (true, true, false) => {
                        Some("Box(Modifier.alignByBaseline().bernRowYields()) {")
                    }
                    (true, false, _) => Some("Box(Modifier.alignByBaseline()) {"),
                    (false, true, true) => Some("Box(Modifier.bernRowYields(ellipsizes = true)) {"),
                    (false, true, false) => Some("Box(Modifier.bernRowYields()) {"),
                    (false, false, _) => None,
                };
                if let Some(open) = row_box {
                    out.open(open);
                }
                let own = if repeats {
                    Ctx {
                        window: false,
                        ..ctx.clone()
                    }
                } else {
                    Ctx {
                        scope: if row_box.is_some() {
                            Scope::Other
                        } else {
                            ctx.scope
                        },
                        stagger: false,
                        layer: false,
                        baseline: false,
                        overflow: None,
                        window: false,
                        ..ctx.clone()
                    }
                };
                // Text cannot be shorter than its line: in a row of a given
                // height it keeps its own and stands out of the row by the
                // row's alignment instead of being cut.
                let overflow = ctx
                    .overflow
                    .filter(|_| matches!(element.kind.as_str(), "Text" | "Label"));
                if let Some(align) = overflow {
                    out.open(format!(
                        "Box(Modifier.wrapContentHeight({align}, unbounded = true)) {{"
                    ));
                }
                // The whole application runs with reduced motion while
                // this holds.
                if let Some(reduce) = element.expr("reduce_motion") {
                    out.line(format!("BernReduceMotion({})", self.expr(reduce)));
                }
                // On a rail, the element sits at its fraction or between
                // two.
                let placement = self.placement(element);
                if let Some(place) = &placement {
                    out.open(format!("BernPlace({place}) {{"));
                }
                // Added later, as an item of a list, the element plays its
                // appearing transition; a direct child of a staggering
                // container waits for its turn.
                // A modal plays its transitions on its card, above the
                // window.
                let appear = element
                    .keyword("appear")
                    .filter(|_| !ctx.animated && element.kind != "Modal");
                let turns = ctx.stagger && self.staggers;
                let unstaggered =
                    turns && !repeats && appear.is_none() && Self::appears_below(element);
                if unstaggered {
                    out.open("BernUnstaggered {");
                }
                let appear_flex = if appear.is_some() {
                    self.element_flex(element, &own)
                } else {
                    String::new()
                };
                if let Some(name) = appear {
                    let staggered = if turns { ", staggered = true" } else { "" };
                    let delay = element
                        .number("appear_delay")
                        .map(|delay| format!(", delay = {}", double(delay)))
                        .unwrap_or_default();
                    let modifier = if appear_flex.is_empty() {
                        String::new()
                    } else {
                        format!(", modifier = Modifier{appear_flex}")
                    };
                    out.open(format!(
                        "BernAppear({}{staggered}{delay}{modifier}) {{",
                        self.transition_args(Some(name))
                    ));
                }
                // `BernAppear` owns a layout node above the element, so any
                // enclosing row/column weight was lifted onto it above.
                let own = Ctx {
                    scope: if appear.is_some() {
                        Scope::Other
                    } else {
                        own.scope
                    },
                    ..own
                };
                // Effects on the element as a whole: a nudge, the look that
                // follows scrolling, and an area a resting mouse lets the
                // window rest over.
                let mut effects = String::new();
                let nudge_scale = float(element.number("nudge_scale").unwrap_or(1.06));
                // The light goes outside any turning, under the pointer;
                // the blur is innermost, so the light on top stays sharp.
                let corner = float(element.number("corner").unwrap_or(0.0));
                if let Some(radius) = element.number("glow") {
                    effects.push_str(&format!(
                        ".bernGlow({}, {}, {corner})",
                        float(radius),
                        float(element.number("glow_opacity").unwrap_or(0.4))
                    ));
                }
                if let Some(when) = element.expr("spin") {
                    effects.push_str(&format!(
                        ".bernSpin({}, {})",
                        self.expr(when),
                        double(element.number("spin_period").unwrap_or(1.0))
                    ));
                }
                if let Some(when) = element.expr("nudge") {
                    effects.push_str(&format!(
                        ".bernNudge({}, {}, {nudge_scale})",
                        self.expr(when),
                        crate::style::motion(
                            self.app,
                            element.keyword("nudge_motion").unwrap_or("jelly")
                        )
                    ));
                }
                if let Some(key) = element.expr("nudge_key") {
                    effects.push_str(&format!(
                        ".bernNudgeKey({{ {} }}, {}, {nudge_scale})",
                        self.expr(key),
                        crate::style::motion(
                            self.app,
                            element.keyword("nudge_motion").unwrap_or("jelly")
                        )
                    ));
                }
                let (scale, opacity) = (
                    element.number("scroll_scale"),
                    element.number("scroll_opacity"),
                );
                if scale.is_some() || opacity.is_some() {
                    effects.push_str(&format!(
                        ".bernScrollEffect({}, {}, {}, {})",
                        float(scale.unwrap_or(1.0)),
                        float(opacity.unwrap_or(1.0)),
                        float(element.number("scroll_origin_x").unwrap_or(0.5)),
                        float(element.number("scroll_origin_y").unwrap_or(0.5))
                    ));
                }
                if let Some(seconds) = element.number("idle_area") {
                    effects.push_str(&format!(".bernIdleArea({})", double(seconds)));
                }
                if let Some(hidden) = element.expr("cursor_hidden") {
                    effects.push_str(&format!(".bernCursorHidden({})", self.expr(hidden)));
                }
                // A radius that follows state moves with the element's
                // `animate` spring.
                if let Some(radius) = self.length(element, "blur")
                    && !bern_target_api::svg::static_preblur(element)
                {
                    effects.push_str(&format!(".bernBlur({radius}, {corner})"));
                }
                if !bern_ir::spec::has_own_opacity(&element.kind)
                    && let Some(opacity) = element.expr("opacity")
                {
                    let motion = element
                        .keyword("animate")
                        .map(|token| format!(", {}", crate::style::motion(self.app, token)))
                        .unwrap_or_default();
                    effects.push_str(&format!(
                        ".bernOpacity(({}).toFloat(){motion})",
                        self.expr(opacity)
                    ));
                }
                if !effects.is_empty() {
                    let flex = self.element_flex(element, &own);
                    if flex.is_empty() {
                        out.open(format!("Box(Modifier{effects}) {{"));
                    } else {
                        out.open(format!(
                            "Box(Modifier{flex}{effects}, propagateMinConstraints = true) {{"
                        ));
                    }
                }
                // A part fixed to one appearance, with what opens from it.
                let appearance = element.keyword("appearance");
                if let Some(appearance) = appearance {
                    out.open(format!(
                        "BernAppearance(dark = {}) {{",
                        appearance == "dark"
                    ));
                }
                // A rail or a canvas that is a layer of a stack, directly,
                // takes the size the other layers give the stack: a rail
                // holding only spans without a thickness of their own, a
                // canvas without a size, its backdrop.
                let tint = element.keyword("tint");
                if let Some(tint) = tint {
                    out.open(format!("BernTint({}) {{", string(tint)));
                }
                let direct = tint.is_none()
                    && appear.is_none()
                    && effects.is_empty()
                    && appearance.is_none()
                    && element.keyword("hero").is_none();
                // Inside the effects Box, the receiver is `BoxScope` rather
                // than the outer `RowScope` or `ColumnScope`, so any flex
                // weight was lifted onto the Box above.
                let own = Ctx {
                    scope: if !effects.is_empty() {
                        Scope::Other
                    } else {
                        own.scope
                    },
                    layer: if repeats {
                        own.layer
                    } else {
                        ctx.layer
                            && direct
                            && matches!(element.kind.as_str(), "Rail" | "Canvas" | "NativeView")
                    },
                    ..own
                };
                match element.keyword("hero") {
                    Some(hero) => {
                        let key = match element.expr("hero_key") {
                            Some(key) => format!("\"{hero}-${{{}}}\"", self.expr(key)),
                            None => string(hero),
                        };
                        out.open(format!(
                            "BernHero({key}, {}) {{",
                            crate::style::motion(self.app, "hero")
                        ));
                        self.element(out, element, &own);
                        out.close("}");
                    }
                    None => self.element(out, element, &own),
                }
                if tint.is_some() {
                    out.close("}");
                }
                if appearance.is_some() {
                    out.close("}");
                }
                if !effects.is_empty() {
                    out.close("}");
                }
                if appear.is_some() {
                    out.close("}");
                }
                if unstaggered {
                    out.close("}");
                }
                if placement.is_some() {
                    out.close("}");
                }
                if overflow.is_some() {
                    out.close("}");
                }
                if row_box.is_some() {
                    out.close("}");
                }
                if window.is_some() {
                    out.close("}");
                }
            }
            Node::Component(reference) => {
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
                                    Some(format!("{} = {}", member(&param.name), self.expr(expr)))
                                }
                                _ => None,
                            }),
                        _ => None,
                    })
                    .collect();
                let query_root = self.app.has_query_presentation_root(&component.body);
                let fills = ctx.scope == Scope::Row
                    && self.fills_width(
                        std::slice::from_ref(&component.body),
                        &mut std::collections::HashSet::from([component.name.clone()]),
                    );
                let keeps = fills
                    && self.spaced_width(
                        std::slice::from_ref(&component.body),
                        &mut std::collections::HashSet::from([component.name.clone()]),
                    );
                let flex_root = matches!(
                    &component.body,
                    Node::Element(root)
                        if matches!(root.kind.as_str(), "ScrollView" | "Table" | "SplitPane")
                            || (root.kind == "Row"
                                && root.prop("width").is_none()
                                && root.children.iter().any(|child| matches!(child, Node::Element(el) if el.kind == "Spacer")))
                );
                let yields = ctx.scope == Scope::Row
                    && !fills
                    && self.yields_width(
                        std::slice::from_ref(&component.body),
                        &mut std::collections::HashSet::from([component.name.clone()]),
                    );
                let ellipsizes = yields
                    && self.ellipsizes_width(
                        std::slice::from_ref(&component.body),
                        &mut std::collections::HashSet::from([component.name.clone()]),
                    );
                let yield_mod = if ellipsizes {
                    "bernRowYields(ellipsizes = true)"
                } else {
                    "bernRowYields()"
                };
                // Forward every row modifier to the query presentation so a
                // hidden query emits no empty placeholder Box in the row.
                if query_root {
                    let mut root_mod = ctx
                        .query_modifier
                        .map(str::to_string)
                        .unwrap_or_else(|| "Modifier".into());
                    let mut changed = ctx.query_modifier.is_some();
                    if ctx.scope == Scope::Row && fills && !flex_root {
                        root_mod.push_str(if keeps {
                            ".weight(1f).bernRowKeeps()"
                        } else {
                            ".weight(1f)"
                        });
                        changed = true;
                    }
                    if ctx.baseline && !fills {
                        root_mod.push_str(".alignByBaseline()");
                        changed = true;
                    }
                    if yields {
                        root_mod.push('.');
                        root_mod.push_str(yield_mod);
                        changed = true;
                    }
                    if changed {
                        args.push(format!("__bernRootModifier = {root_mod}"));
                    }
                }
                let call = format!("{}({})", names::component(&component.name), args.join(", "));
                // In a column or row the component's layout can take the
                // free room there, as it would written in place.
                let call = match ctx.scope {
                    Scope::Column if !ctx.scroll_content => {
                        format!(
                            "CompositionLocalProvider(LocalBernFlex provides this) {{ {call} }}"
                        )
                    }
                    Scope::Row if fills && flex_root => {
                        format!(
                            "CompositionLocalProvider(LocalBernFlex provides this) {{ {call} }}"
                        )
                    }
                    Scope::Row if fills && !query_root => {
                        let weight = if keeps {
                            ".weight(1f).bernRowKeeps()"
                        } else {
                            ".weight(1f)"
                        };
                        format!("Box(Modifier{weight}) {{ {call} }}")
                    }
                    Scope::Column | Scope::Row | Scope::Other | Scope::Flow => call,
                };
                // A component written in the window takes the window's room
                // as its body would.
                let window = ctx
                    .window
                    .then(|| self.window_body(&component.body))
                    .flatten();
                match (ctx.baseline && !fills && !query_root, yields && !query_root) {
                    (true, true) => out.line(format!(
                        "Box(Modifier.alignByBaseline().{yield_mod}) {{ {call} }}"
                    )),
                    (true, false) => {
                        out.line(format!("Box(Modifier.alignByBaseline()) {{ {call} }}"))
                    }
                    (false, true) => out.line(format!("Box(Modifier.{yield_mod}) {{ {call} }}")),
                    (false, false) => {
                        if let Some(open) = window {
                            out.line(format!("{open} {call} }}"));
                        } else {
                            out.line(call);
                        }
                    }
                }
            }
            Node::If(node) if Self::branches_move(node) => self.animated_if(out, node, ctx),
            Node::If(node) => self.if_node(out, node, ctx, &|out, body| self.nodes(out, body, ctx)),
            Node::IfLet(node) => self.if_let(out, node, &|out, body| self.nodes(out, body, ctx)),
            Node::Match(node) => {
                self.match_node(out, node, &|out, body| self.nodes(out, body, ctx))
            }
        }
    }

    fn if_node(&self, out: &mut Out, node: &IfNode, _ctx: &Ctx, body: &dyn Fn(&mut Out, &[Node])) {
        for (index, (condition, nodes)) in node.branches.iter().enumerate() {
            if index == 0 {
                out.open(format!("if ({}) {{", self.expr(condition)));
            } else {
                out.close(format!("}} else if ({}) {{", self.expr(condition)));
                out.indent += 1;
            }
            body(out, nodes);
        }
        if !node.otherwise.is_empty() {
            out.close("} else {");
            out.indent += 1;
            body(out, &node.otherwise);
        }
        out.close("}");
    }

    fn if_let(&self, out: &mut Out, node: &IfLetNode, body: &dyn Fn(&mut Out, &[Node])) {
        let var = member(&node.var);
        out.open(format!("({}).let {{ {var} ->", self.expr(&node.value)));
        out.open(format!("if ({var} != null) {{"));
        body(out, &node.then);
        if !node.otherwise.is_empty() {
            out.close("} else {");
            out.indent += 1;
            body(out, &node.otherwise);
        }
        out.close("}");
        out.close("}");
    }

    fn match_node(&self, out: &mut Out, node: &MatchNode, body: &dyn Fn(&mut Out, &[Node])) {
        let def = self.types().enum_def(&node.enum_name).expect("enum");
        out.open(format!(
            "when (val bernValue = {}) {{",
            self.expr(&node.value)
        ));
        for arm in &node.arms {
            out.open(format!("{} -> {{", case_pattern(def, arm)));
            for line in arm_bindings(def, arm) {
                out.line(line);
            }
            body(out, &arm.body);
            out.close("}");
        }
        out.close("}");
    }

    pub(super) fn keep_alive_match_node(
        &self,
        out: &mut Out,
        node: &MatchNode,
        body: &dyn Fn(&mut Out, &[Node]),
    ) {
        let def = self.types().enum_def(&node.enum_name).expect("enum");
        out.open(format!(
            "BernKeepAlivePages(activeKey = {}) {{ bernValue ->",
            self.expr(&node.value)
        ));
        out.open("when (bernValue) {");
        for arm in &node.arms {
            out.open(format!("{} -> {{", case_pattern(def, arm)));
            for line in arm_bindings(def, arm) {
                out.line(line);
            }
            body(out, &arm.body);
            out.close("}");
        }
        out.close("}");
        out.close("}");
    }

    fn element(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        // A button realizes its own; the others stand inside theirs.
        if element.kind != "Button" && element.has_pointer_events() {
            self.with_pointer_events(out, element, ctx);
        } else {
            self.element_view(out, element, ctx);
        }
    }

    fn element_view(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        match element.kind.as_str() {
            "Text" => self.text_view(out, element),
            "Canvas" => self.canvas(out, element, ctx),
            "Label" => self.label_view(out, element),
            "Button" | "IconButton" => self.context_menu(out, element, ctx),
            "TextInput" => self.text_input(out, element, ctx),
            "Search" if element.keyword("style") == Some("palette") => {
                self.search_palette(out, element, ctx)
            }
            "Search" => self.search(out, element, ctx),
            "Toast" => self.toast(out, element),
            "Inspector" => self.inspector(out, element, ctx),
            "SplitButton" => self.split_button(out, element, ctx),
            "PopoverButton" => self.popover_button(out, element, ctx, false),
            // Shown by its sidebar.
            "SidebarFooter" => {}
            "Drop" => self.drop_zone(out, element, ctx),
            "Switch" => self.switch(out, element, ctx),
            "Slider" => self.slider(out, element, ctx),
            "NumberInput" => self.number_input(out, element, ctx),
            "DatePicker" => self.date_picker(out, element, ctx),
            "TimePicker" => self.time_picker(out, element, ctx),
            "ColorPicker" => self.color_picker(out, element, ctx),
            "Picker" => self.picker(out, element, ctx),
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
            "Progress" => self.progress(out, element),
            "Form" => self.form(out, element, ctx),
            "Section" => self.section(out, element, ctx),
            "Column" | "Row" => self.column_or_row(out, element, ctx),
            "Grid" => self.grid(out, element, ctx),
            "Stack" => self.stack(out, element, ctx),
            "FocusRegion" => {
                out.open("BernFocusRegion {");
                self.nodes(out, &element.children, &ctx.within(Scope::Other));
                out.close("}");
            }
            "WindowDragArea" => {
                out.open("BernWindowDragArea {");
                self.nodes(out, &element.children, &ctx.within(Scope::Other));
                out.close("}");
            }
            "ScaleBox" => self.scale_box(out, element, ctx),
            "Positioned" => self.positioned(out, element, ctx),
            "Marquee" => self.marquee(out, element, ctx),
            "Accordion" => self.accordion(out, element, ctx),
            "Flow" => self.flow(out, element, ctx),
            "Modal" => self.modal(out, element, ctx),
            "Timer" => self.timer(out, element),
            "Watch" => self.watch(out, element),
            "Shortcut" => self.key_shortcut(out, element),
            "ShortcutInput" => self.shortcut_input(out, element, ctx),
            "ControlGroup" => self.control_group(out, element, ctx),
            "SearchItem" => self.search_item(out, element, ctx),
            "Rail" => self.rail(out, element, ctx),
            "Svg" => self.svg(out, element),
            "WebPage" => self.web_page(out, element),
            "Image" => self.image(out, element, ctx),
            "Skeleton" => self.skeleton_view(out, element),
            "Spacer" => match ctx.scope {
                Scope::Row => out.line("Spacer(Modifier.weight(1f).bernRowSpacer())"),
                Scope::Column | Scope::Flow => out.line("Spacer(Modifier.weight(1f))"),
                Scope::Other => out.line("Spacer(Modifier.size(8.dp))"),
            },
            // Android windows have no buttons of their own.
            "WindowButtons" => {}
            "Divider" => match ctx.scope {
                Scope::Row => out.line("VerticalDivider(Modifier.bernRowDivider())"),
                _ => out.line("HorizontalDivider()"),
            },
            "ScrollView"
                if element.prop("snap").is_some()
                    || element.prop("position").is_some()
                    || element.prop("browsing").is_some()
                    || element.prop("page").is_some()
                    || element.prop("scroll_to").is_some()
                    || self.scroll_effects(&element.children) =>
            {
                self.tracked_scroll_view(out, element, ctx)
            }
            "Pinch" | "Swipe" => self.gesture(out, element, ctx),
            "ScreenBrightness" => self.screen_brightness(out, element),
            "ScrollView" => self.scroll_view(out, element, ctx),
            "List" | "ForEach" => self.list(out, element, ctx),
            "PreviewList" => self.preview_list(out, element, ctx),
            "Query" => self.query(out, element, ctx),
            "Video" => self.video(out, element, ctx),
            "NativeView" => self.native_view(out, element, ctx),
            "SplitView" => self.split_view(out, element, ctx),
            "Navigation" => self.navigation(out, element, ctx),
            "NavLink" => self.nav_link(out, element, ctx),
            "Tabs" => self.tabs(out, element, ctx),
            "Toolbar" => self.toolbar(out, element, ctx),
            "Menu" => self.menu(out, element, ctx),
            "Table" => self.table(out, element, ctx),
            "Adaptive" => self.adaptive(out, element, ctx),
            "LanguagePicker" => self.language_picker(out, element, ctx),
            "Detail" | "DetailFooter" | "Destination" | "Tab" | "Sidebar" | "SidebarItem"
            | "SidebarHeader"
            | "WindowSet" | "Window" | "Layout" | "MenuItem" | "AlertAction" | "TabAccessory"
            | "PickerOption" | "TableColumn" | "TableMenu" | "ContextMenu" | "DoubleTap"
            | "WheelUp" | "WheelDown" | "Hover"
            // Android has no menu bar for applications.
            | "MenuBar" | "CommandMenu" | "CommandItem"
            // Nor a status area.
            | "StatusItem" => {
                // Realized by their parents.
            }
            other => out.line(format!("// unsupported {other}")),
        }
    }
}

/// The platform's name in `style!`.
const PLATFORM: &str = "android";

/// The pattern of one `match` arm: a variant, or `else` for `_`.
fn case_pattern(def: &EnumDef, arm: &MatchArm) -> String {
    let Some(index) = arm.variant else {
        return "else".into();
    };
    let variant = &def.variants[index as usize];
    // Unit variants are values; variants with fields are classes.
    if variant.fields.is_empty() {
        format!("{}.{}", value_type(&def.name), variant.name)
    } else {
        format!("is {}.{}", value_type(&def.name), variant.name)
    }
}

/// `val name = bernValue.field` for the bindings of one arm.
fn arm_bindings(def: &EnumDef, arm: &MatchArm) -> Vec<String> {
    let Some(index) = arm.variant else {
        return Vec::new();
    };
    let variant = &def.variants[index as usize];
    arm.bindings
        .iter()
        .map(|binding| {
            format!(
                "val {} = bernValue.{}",
                member(&binding.name),
                member(&variant.fields[binding.field].name)
            )
        })
        .collect()
}
