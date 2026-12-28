//! Layout containers: stacks, layers, rails, grids, scroll views,
//! forms, repetitions, queries and adaptive layouts.

use super::values::swift_type;
use super::{Ctx, Generator, Out, Platform};
use crate::names::{double, member, string};
use bern_ir::{Element, ExprKind, Node, Prop};
use bern_protocol::{Type, Value};

impl Generator<'_> {
    /// A container's declared `width`, `max_width` and `height`.
    fn frame(&self, out: &mut Out, element: &Element) {
        let width = self.length(element, "width");
        let height = self.length(element, "height");
        let max_width = match element.prop("max_width") {
            Some(Prop::Number { value }) if *value > 0.0 && value.is_finite() => {
                Some(double(*value))
            }
            Some(Prop::Number { .. }) => None,
            Some(Prop::Expr { expr }) => Some(format!("Double({})", self.expr(expr))),
            _ => None,
        };
        if width.is_none() && height.is_none() && max_width.is_none() {
            return;
        }
        // A stack of a given size places its layers by its alignment in
        // that size too, not only against each other. A column or a row
        // larger than its items starts them at its top and its leading
        // edge, as on the other targets, its alignment placing them across.
        let alignment = match (element.kind.as_str(), element.keyword("align")) {
            ("Stack", Some(align)) if align != "center" => {
                format!(", alignment: {}", stack_alignment(Some(align)))
            }
            ("Column", align) => format!(
                ", alignment: {}",
                match align {
                    Some("center") => ".top",
                    Some("trailing") => ".topTrailing",
                    _ => ".topLeading",
                }
            ),
            ("Row", align) => format!(
                ", alignment: {}",
                match align {
                    Some("top") => ".topLeading",
                    Some("bottom") => ".bottomLeading",
                    _ => ".leading",
                }
            ),
            _ => String::new(),
        };
        if width.is_some() || height.is_some() {
            out.line(format!(
                ".frame(width: {}, height: {}{alignment})",
                width.unwrap_or_else(|| "nil".into()),
                height.unwrap_or_else(|| "nil".into())
            ));
        }
        if let Some(max_width) = max_width {
            out.line(format!(".bernMaxWidth({max_width})"));
        }
    }

    /// `padding` on every edge; `padding_x` and `padding_y` on the
    /// horizontal and vertical edges, in place of `padding` there.
    fn padding(&self, out: &mut Out, element: &Element) {
        let all = self.length(element, "padding");
        let x = self.length(element, "padding_x");
        let y = self.length(element, "padding_y");
        match (all, x.as_ref(), y.as_ref()) {
            (Some(all), None, None) => out.line(format!(".padding({all})")),
            (all, x, y) => {
                if let Some(x) = x.cloned().or(all.clone()) {
                    out.line(format!(".padding(.horizontal, {x})"));
                }
                if let Some(y) = y.cloned().or(all) {
                    out.line(format!(".padding(.vertical, {y})"));
                }
            }
        }
    }

    /// Collects item-count expressions for direct lowered-list children of a
    /// vertical `Column` inside a scroll view so `BernScrollColumn` can choose
    /// an eager `VStack` for short-to-medium collections and `LazyVStack` for
    /// large ones. Returns `None` when any lowered list lives inside control
    /// flow (where its `items` expression might reference an inner binding).
    fn direct_lowered_list_count_expr(&self, children: &[Node]) -> Option<String> {
        let mut counts = Vec::new();
        for node in children {
            match node {
                Node::Element(element) if bern_ir::lowered_list_align(element).is_some() => {
                    let each = bern_ir::lazy_grid_items(element)?;
                    let items = each.expr("items")?;
                    counts.push(format!("({}).count", self.expr(items)));
                }
                Node::If(node) => {
                    if node
                        .branches
                        .iter()
                        .any(|(_, body)| bern_ir::holds_lowered_list(body))
                        || bern_ir::holds_lowered_list(&node.otherwise)
                    {
                        return None;
                    }
                }
                Node::IfLet(node) => {
                    if bern_ir::holds_lowered_list(&node.then)
                        || bern_ir::holds_lowered_list(&node.otherwise)
                    {
                        return None;
                    }
                }
                Node::Match(node)
                    if node
                        .arms
                        .iter()
                        .any(|arm| bern_ir::holds_lowered_list(&arm.body)) =>
                {
                    return None;
                }
                _ => {}
            }
        }
        if counts.is_empty() {
            None
        } else {
            Some(counts.join(" + "))
        }
    }

    pub(super) fn column_or_row(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let (visual_children, effects) = self.split_background_effects(&element.children, false);
        let has_visual = visual_children
            .iter()
            .any(|node| self.is_guaranteed_single_view(node));
        let lift_effects = has_visual && !effects.is_empty();
        let children: &[Node] = if lift_effects {
            &visual_children
        } else {
            &element.children
        };
        let is_lowered_column = element.kind == "Column" && bern_ir::holds_lowered_list(children);
        let adaptive_count = if is_lowered_column && ctx.snap_level == 0 && !ctx.scroll_items {
            self.direct_lowered_list_count_expr(children)
        } else {
            None
        };
        let (stack, alignment) = if element.kind == "Column" {
            (
                // A column with a list in a scroll view builds its rows as
                // they come into sight.
                if is_lowered_column {
                    "LazyVStack"
                } else {
                    "VStack"
                },
                match element.keyword("align") {
                    Some("center") => ".center",
                    Some("trailing") => ".trailing",
                    _ => ".leading",
                },
            )
        } else {
            (
                "HStack",
                match element.keyword("align") {
                    Some("top") => ".top",
                    Some("bottom") => ".bottom",
                    Some("baseline") => ".firstTextBaseline",
                    _ => ".center",
                },
            )
        };
        let spacing = self
            .length(element, "gap")
            .map(|gap| format!(", spacing: {gap}"))
            .unwrap_or_default();
        if element.kind == "Row" {
            if bern_ir::lazy_row_items(element).is_some() {
                out.open(format!(
                    "SwiftUI.LazyHStack(alignment: {alignment}{spacing}) {{"
                ));
            } else {
                let fills_height = if element.prop("height").is_some() {
                    ", fillsHeight: true"
                } else {
                    ""
                };
                out.open(format!(
                    "BernRow(alignment: {alignment}{spacing}{fills_height}) {{"
                ));
            }
            self.nodes(
                out,
                children,
                &Ctx {
                    row: true,
                    fold_row_spacer: bern_ir::can_fold_row_spacer(children),
                    ..ctx.clone()
                },
            );
        } else if let Some(count_expr) = adaptive_count {
            out.open(format!(
                "BernScrollColumn(alignment: {alignment}{spacing}, lazy: ({count_expr}) > 80) {{"
            ));
            self.nodes(out, children, ctx);
        } else {
            out.open(format!(
                "SwiftUI.{stack}(alignment: {alignment}{spacing}) {{"
            ));
            self.nodes(out, children, ctx);
        }
        out.close("}");
        if lift_effects {
            self.emit_background_effect_tree(out, &effects);
        }
        self.padding(out, element);
        self.frame(out, element);
        self.toolbar(out, &element.children, ctx);
    }

    /// Whether any node in `nodes` (descending through control flow and
    /// referenced sub-components) uses SwiftUI modifiers or `PreferenceKey`s
    /// that must bubble out to an enclosing window/shell (`Toolbar`, `Search`,
    /// `SearchItem`, `Modal`, `BottomSheet`, `Alert`, `SplitView`, `Tabs`, or
    /// `Stack(under_bars: true)`), which cannot cross an `NSHostingController`
    /// boundary inside `BernMacScrollView`.
    fn subtree_uses_hoisted_modifiers(&self, nodes: &[Node]) -> bool {
        fn visit(
            this: &Generator<'_>,
            node: &Node,
            visited: &mut std::collections::HashSet<String>,
        ) -> bool {
            match node {
                Node::Element(el) => {
                    if matches!(
                        el.kind.as_str(),
                        "Toolbar"
                            | "Search"
                            | "SearchItem"
                            | "Modal"
                            | "BottomSheet"
                            | "Alert"
                            | "SplitView"
                            | "Tabs"
                    ) || (el.kind == "Stack" && el.keyword("under_bars") == Some("true"))
                    {
                        return true;
                    }
                    el.children
                        .iter()
                        .chain(el.skeleton.iter().flatten())
                        .any(|child| visit(this, child, visited))
                }
                Node::Component(call) => {
                    if visited.insert(call.component.clone())
                        && let Some(component) = this.app.component(&call.component)
                    {
                        return visit(this, &component.body, visited);
                    }
                    false
                }
                Node::If(branch) => branch
                    .branches
                    .iter()
                    .flat_map(|(_, body)| body.iter())
                    .chain(branch.otherwise.iter())
                    .any(|child| visit(this, child, visited)),
                Node::IfLet(branch) => branch
                    .then
                    .iter()
                    .chain(branch.otherwise.iter())
                    .any(|child| visit(this, child, visited)),
                Node::Match(branch) => branch
                    .arms
                    .iter()
                    .flat_map(|arm| arm.body.iter())
                    .any(|child| visit(this, child, visited)),
            }
        }
        let mut visited = std::collections::HashSet::new();
        nodes.iter().any(|node| visit(self, node, &mut visited))
    }

    /// Inspects a `Stack`'s subtree for interactive controls, toolbars,
    /// `under_bars: true` layers, and navigation shells, descending through
    /// control flow and referenced sub-components (guarded against cycles).
    /// Detached overlays (`Modal`, `BottomSheet`, `Alert`, `ContextMenu`,
    /// `TableMenu`) and popup/menu bodies (`PopoverButton`, `SplitButton`,
    /// `Menu`, `Search`) render in separate surfaces, so their children are
    /// not attributed to the enclosing `Stack`.
    fn inspect_cover_subtree(
        &self,
        node: &Node,
        visited: &mut std::collections::HashSet<String>,
        has_controls: &mut bool,
        has_toolbar: &mut bool,
        has_under_bars: &mut bool,
        has_shell: &mut bool,
    ) {
        match node {
            Node::Element(el) => {
                match el.kind.as_str() {
                    "Modal" | "BottomSheet" | "Alert" | "ContextMenu" | "TableMenu" => return,
                    "PopoverButton" | "SplitButton" | "Menu" | "Search" => {
                        *has_controls = true;
                        return;
                    }
                    "Toolbar" => {
                        *has_toolbar = true;
                        *has_controls = true;
                    }
                    "SplitView" | "Tabs" => {
                        *has_shell = true;
                    }
                    _ => {
                        if el.kind == "Stack" && el.keyword("under_bars") == Some("true") {
                            *has_under_bars = true;
                        }
                        if bern_ir::spec::component(&el.kind).is_some_and(|spec| spec.interactive) {
                            *has_controls = true;
                        }
                    }
                }
                for child in el.children.iter().chain(el.skeleton.iter().flatten()) {
                    self.inspect_cover_subtree(
                        child,
                        visited,
                        has_controls,
                        has_toolbar,
                        has_under_bars,
                        has_shell,
                    );
                }
            }
            Node::Component(call) => {
                if visited.insert(call.component.clone())
                    && let Some(component) = self.app.component(&call.component)
                {
                    self.inspect_cover_subtree(
                        &component.body,
                        visited,
                        has_controls,
                        has_toolbar,
                        has_under_bars,
                        has_shell,
                    );
                }
            }
            Node::If(branch) => {
                for child in branch
                    .branches
                    .iter()
                    .flat_map(|(_, body)| body.iter())
                    .chain(branch.otherwise.iter())
                {
                    self.inspect_cover_subtree(
                        child,
                        visited,
                        has_controls,
                        has_toolbar,
                        has_under_bars,
                        has_shell,
                    );
                }
            }
            Node::IfLet(branch) => {
                for child in branch.then.iter().chain(branch.otherwise.iter()) {
                    self.inspect_cover_subtree(
                        child,
                        visited,
                        has_controls,
                        has_toolbar,
                        has_under_bars,
                        has_shell,
                    );
                }
            }
            Node::Match(branch) => {
                for child in branch.arms.iter().flat_map(|arm| arm.body.iter()) {
                    self.inspect_cover_subtree(
                        child,
                        visited,
                        has_controls,
                        has_toolbar,
                        has_under_bars,
                        has_shell,
                    );
                }
            }
        }
    }

    pub(super) fn stack(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let alignment = stack_alignment(element.keyword("align"));
        // A rail or a canvas without a size among the layers takes the size
        // of the others.
        let rails = has_rail_layer(&element.children);
        out.open(if rails {
            // A stack of a given size gives that size to its backdrops.
            let size = ["width", "height"]
                .into_iter()
                .filter_map(|name| {
                    self.length(element, name)
                        .map(|length| format!(", {name}: {length}"))
                })
                .collect::<String>();
            // With a backdrop it fills across what it stands in, as a block
            // does, and keeps the length its other layers give it; in a row
            // it keeps its size.
            let across = if !ctx.row
                && element.prop("width").is_none()
                && has_backdrop_layer(&element.children)
            {
                ", fillsWidth: true"
            } else {
                ""
            };
            format!("BernLayers(alignment: {alignment}{size}{across}) {{")
        } else {
            format!("SwiftUI.ZStack(alignment: {alignment}) {{")
        });
        let moving_layer = element.children.iter().any(|node| match node {
            Node::If(node) => node
                .branches
                .iter()
                .map(|(_, body)| body)
                .chain(std::iter::once(&node.otherwise))
                .any(|body| self.children_motion(body).is_some()),
            Node::Match(node) => node
                .arms
                .iter()
                .any(|arm| self.children_motion(&arm.body).is_some()),
            _ => false,
        });
        self.nodes(
            out,
            &element.children,
            &Ctx {
                layers: moving_layer,
                in_stack: true,
                ..ctx.clone()
            },
        );
        out.close("}");
        self.frame(out, element);
        let has_under_bars_backdrop = element.children.iter().any(|node| {
            matches!(
                node,
                Node::Element(child)
                    if child.kind == "Stack" && child.keyword("under_bars") == Some("true")
            )
        });
        // The whole window to its edges, under its bars: the title bar and
        // toolbar of a Mac window, a phone's status bar and home indicator.
        let under_bars = element.keyword("under_bars") == Some("true");
        let unconstrained = element.prop("width").is_none() && element.prop("height").is_none();
        let mut covers_window = false;
        if matches!(self.platform, Platform::Macos | Platform::Ios) && (under_bars || unconstrained)
        {
            let mut visited = std::collections::HashSet::new();
            let (mut has_controls, mut has_toolbar, mut has_under_bars, mut has_shell) =
                (false, false, false, false);
            for child in &element.children {
                self.inspect_cover_subtree(
                    child,
                    &mut visited,
                    &mut has_controls,
                    &mut has_toolbar,
                    &mut has_under_bars,
                    &mut has_shell,
                );
            }
            // A layer under the bars with controls of its own is a page over
            // the window, which hides the sidebar: the split view's button to
            // show or hide it goes while the layer shows. A full-window overlay
            // page (outside any SplitView/Tabs) that carries both a Toolbar and
            // an under-bars backdrop also covers the window.
            covers_window = if under_bars {
                has_controls
            } else {
                !has_shell && has_toolbar && has_under_bars
            };
        }
        if under_bars {
            out.line(format!(
                ".frame(maxWidth: .infinity, maxHeight: .infinity, alignment: {alignment})"
            ));
            out.line(match self.platform {
                Platform::Macos => ".ignoresSafeArea(.all, edges: .top)",
                Platform::Ios | Platform::Tvos | Platform::Watchos => {
                    ".ignoresSafeArea(.container)"
                }
            });
            // Over the layer the title bar keeps its controls, not the
            // window's title, also when the content before had a split
            // view that titled it.
            // The layer stands in for the window's bars: its scroll views
            // draw no edge of the bars over their content.
            out.line(".bernScrollEdgeEffectHidden()");
            if self.platform == Platform::Macos {
                out.line(".bernToolbarTitleHidden()");
            }
        } else if has_under_bars_backdrop {
            // Sibling scroll views over a full-bleed backdrop share the
            // window's bar area without drawing an opaque bar edge over it.
            out.line(".bernScrollEdgeEffectHidden()");
        }
        if covers_window {
            out.line(".bernSidebarToggleHidden()");
        }
        // A toolbar among the layers belongs to the window, as a column's
        // does.
        self.toolbar(out, &element.children, ctx);
        if let Some(enabled) = element.expr("enabled") {
            let enabled = self.expr(enabled);
            // `disabled` already stops its controls and gestures.
            // Turning hit testing off as well takes a split view's
            // toolbar safe area away on macOS: its columns then
            // slide under the title bar.
            // A split view's columns are hosted apart on macOS: neither
            // modifier reaches them from here, so they learn it from
            // `bernInert` and hide themselves.
            out.line(format!(
                ".disabled(!({enabled})).accessibilityHidden(!({enabled})).environment(\\.bernInert, !({enabled}))"
            ));
        }
        if let Some(style) = self.style_of(element) {
            out.line(format!(
                ".modifier(BernSurface(style: BernStyles.{}))",
                style.name
            ));
        }
    }

    pub(super) fn rail(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let vertical = element.keyword("axis") == Some("vertical");
        let anchor = match element.keyword("anchor") {
            Some("start") => "0",
            Some("end") => "1",
            _ => "0.5",
        };
        let overhang = self
            .length(element, "overhang")
            .map(|overhang| format!(", overhang: {overhang}"))
            .unwrap_or_default();
        out.open(format!(
            "BernRail(vertical: {vertical}, anchor: {anchor}{overhang}) {{"
        ));
        self.nodes(out, &element.children, ctx);
        out.close("}");
        // The rail takes the length it is given.
        out.line(if vertical {
            ".frame(maxHeight: .infinity)"
        } else {
            ".frame(maxWidth: .infinity)"
        });
        out.line(".bernFillsLayers()");
    }

    /// Where an element sits on the `Rail` it stands in.
    pub(super) fn placement(&self, out: &mut Out, element: &Element) {
        let fraction = |name: &str| {
            element
                .expr(name)
                .map(|expr| format!("Double({})", self.expr(expr)))
        };
        let motion = element
            .keyword("animate")
            .map(|token| crate::style::motion(self.app, token))
            .unwrap_or_else(|| "nil".into());
        if let Some(at) = fraction("at") {
            out.line(format!(".bernRailAt({at}, motion: {motion})"));
        } else if let (Some(from), Some(to)) = (fraction("from"), fraction("to")) {
            out.line(format!(
                ".bernRailSpan(from: {from}, to: {to}, motion: {motion})"
            ));
        }
    }

    pub(super) fn grid(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let gap = self.length(element, "gap").unwrap_or_else(|| double(8.0));
        let row_gap = self
            .length(element, "row_gap")
            .unwrap_or_else(|| gap.clone());
        let motion = element
            .keyword("animate")
            .map(|token| crate::style::motion(self.app, token))
            .unwrap_or_else(|| "nil".into());
        let cells = element
            .number("cell_ratio")
            .map(|ratio| {
                format!(
                    ", cellRatio: {}, cellExtra: {}",
                    double(ratio),
                    self.length(element, "cell_extra")
                        .unwrap_or_else(|| double(0.0))
                )
            })
            .unwrap_or_default();
        let minimum = self
            .length(element, "min_width")
            .unwrap_or_else(|| double(120.0));
        if element.keyword("masonry") == Some("true") {
            out.open(format!(
                "BernMasonry(minimum: {minimum}, gap: {gap}, rowGap: {row_gap}) {{"
            ));
            self.nodes(out, &element.children, ctx);
            out.close("}");
            out.line(".frame(maxWidth: .infinity, alignment: .leading)");
            self.padding(out, element);
            return;
        }
        out.open(format!(
            "BernAdaptiveGrid(minimum: {minimum}, gap: {gap}, rowGap: {row_gap}, motion: {motion}{cells}) {{"
        ));
        if cells.is_empty() {
            self.nodes(out, &element.children, ctx);
        } else {
            // A group's modifier applies to each of its views: every
            // item takes the cell's height.
            out.open("SwiftUI.Group {");
            let grid_ctx = Ctx {
                in_fixed_grid_cells: true,
                in_outline_root: false,
                in_chunk_root: false,
                ..ctx.clone()
            };
            self.nodes(out, &element.children, &grid_ctx);
            out.close("}");
            out.line(".bernGridCell()");
        }
        out.close("}");
        out.line(".frame(maxWidth: .infinity, alignment: .leading)");
        self.padding(out, element);
    }

    pub(super) fn flow(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        out.open(format!(
            "BernFlow(gap: {}{}) {{",
            self.length(element, "gap").unwrap_or_else(|| "8.0".into()),
            match element.keyword("align") {
                Some("center") => ", align: 0.5",
                Some("trailing") => ", align: 1",
                _ => "",
            }
        ));
        // A flow is a row that wraps: a spacer takes the rest of its line.
        self.nodes(
            out,
            &element.children,
            &Ctx {
                row: true,
                flow: true,
                ..ctx.clone()
            },
        );
        out.close("}");
    }

    pub(super) fn accordion(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let motion = element
            .keyword("animate")
            .map(|token| crate::style::motion(self.app, token))
            .unwrap_or_else(|| "nil".into());
        let number = |name| {
            element
                .expr(name)
                .map(|expr| self.expr(expr))
                .unwrap_or_else(|| "0".into())
        };
        out.open(format!(
            "BernAccordion(count: Int({}), selected: Int({}), collapsedWidth: {}, gap: {}, height: {}, motion: {motion}) {{",
            number("count"), number("selected"),
            self.length(element, "collapsed_width").unwrap_or_else(|| "86.0".into()),
            self.length(element, "gap").unwrap_or_else(|| "8.0".into()),
            self.length(element, "height").unwrap_or_else(|| "nil".into()),
        ));
        self.nodes(
            out,
            &element.children,
            &Ctx {
                accordion_corner: Some(
                    self.length(element, "corner")
                        .unwrap_or_else(|| "0.0".into()),
                ),
                ..ctx.clone()
            },
        );
        out.close("}");
    }

    pub(super) fn positioned(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        out.open("SwiftUI.ZStack(alignment: .topLeading) {");
        self.nodes(out, &element.children, ctx);
        out.close("}");
        // Its events take the layer's box, before it moves to its place:
        // what comes after the move measures where it was laid out.
        let events = self.pointer_modifier(element, true);
        match element.expr("bleed") {
            Some(bleed) => {
                out.line(format!(
                    ".modifier(BernBleedingLayer(x: {}, y: {}, width: {}, height: {}, bleed: {}{}))",
                    self.length(element, "x").unwrap(),
                    self.length(element, "y").unwrap(),
                    self.length(element, "width").unwrap(),
                    self.length(element, "height").unwrap(),
                    self.expr(bleed),
                    events
                        .map(|events| format!(", events: {events}"))
                        .unwrap_or_default()
                ));
                self.context_menu(out, element, ctx);
            }
            None => {
                // The layer's own layers are placed in its space.
                out.line(".environment(\\.bernSceneRoom, nil)");
                self.frame(out, element);
                if let Some(events) = events {
                    out.line(format!(".modifier({events})"));
                }
                self.context_menu(out, element, ctx);
                out.line(format!(
                    ".offset(x: {}, y: {})",
                    self.length(element, "x").unwrap(),
                    self.length(element, "y").unwrap()
                ));
            }
        }
        out.line(".frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)");
        // SwiftUI otherwise demotes a removed ZStack child behind an opaque
        // video, hiding the entire removal animation.
        if element.keyword("appear").is_some() || element.keyword("disappear").is_some() {
            out.line(".zIndex(1)");
        }
    }

    pub(super) fn scale_box(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        out.open(format!(
            "BernScaleBox(width: {}, height: {}) {{",
            self.length(element, "width").unwrap(),
            self.length(element, "height").unwrap()
        ));
        self.nodes(out, &element.children, ctx);
        out.close("}");
    }

    pub(super) fn marquee(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let mode = element
            .keyword("mode")
            .map(|mode| format!(", mode: .{mode}"))
            .unwrap_or_default();
        let align = element
            .keyword("align")
            .map(|align| format!(", align: .{align}"))
            .unwrap_or_default();
        let reset_key = element
            .expr("reset_key")
            .map(|e| format!(", resetKey: String(describing: {})", self.expr(e)))
            .unwrap_or_default();
        out.open(format!(
            "BernMarquee(duration: {}, phase: {}, paused: {}, opacity: {}{mode}{align}{reset_key}) {{",
            self.length(element, "duration").unwrap(),
            double(element.number("phase").unwrap_or(0.0)),
            element
                .expr("paused")
                .map(|e| self.expr(e))
                .unwrap_or_else(|| "false".into()),
            element
                .expr("opacity")
                .map(|e| format!("Double({})", self.expr(e)))
                .unwrap_or_else(|| "1.0".into())
        ));
        self.nodes(out, &element.children, ctx);
        out.close("}");
    }

    pub(super) fn modal(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let id = element.id.as_deref().unwrap_or(&element.path);
        let from = element
            .keyword("from")
            .map(|name| format!(", from: {}", string(name)))
            .unwrap_or_default();
        let dismiss = element
            .action
            .as_ref()
            .map(|action| format!(", dismiss: {{ {} }}", self.action(action)))
            .unwrap_or_default();
        out.open(format!(
            "BernModal(id: {}, width: {}, height: {}{}{from}{dismiss}) {{",
            string(id),
            self.length(element, "width")
                .unwrap_or_else(|| "960.0".into()),
            // Without a height, as tall as its content.
            self.length(element, "height")
                .unwrap_or_else(|| "nil".into()),
            if element.keyword("cover") == Some("compact") {
                ", cover: true"
            } else {
                ""
            }
        ));
        self.nodes(out, &element.children, ctx);
        out.close("} presentation: { modal in");
        out.indent += 1;
        out.open("AnyView(modal");
        if let Some(line) = self.transition_line(element, false) {
            out.line(line);
        }
        out.close(")");
        out.close("}");
        self.later_motion(out, element);
    }

    pub(super) fn form(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let (visual_children, effects) = self.split_background_effects(&element.children, true);
        out.open("SwiftUI.Form {");
        if self.platform == Platform::Watchos {
            for node in &visual_children {
                self.nodes(out, std::slice::from_ref(node), ctx);
                if matches!(node, Node::Element(child) if child.kind == "Text") {
                    out.line(".listRowBackground(SwiftUI.Color.clear)");
                    out.line(
                        ".listRowInsets(SwiftUI.EdgeInsets(top: 2, leading: 6, bottom: 2, trailing: 6))",
                    );
                }
            }
        } else {
            self.nodes(out, &visual_children, ctx);
        }
        out.close("}");
        out.line(".formStyle(.grouped)");
        // Its fields are rows of the form, without boxes of their own.
        out.line(".environment(\\.bernInForm, true)");
        if self.platform == Platform::Macos {
            // Grouped forms on macOS paint an opaque window fill by default,
            // hiding custom window backdrops behind them; hiding the scroll
            // content background keeps native translucent section cards while
            // letting the backdrop through, and stays identical on plain windows.
            out.line(".bernScrollContentBackgroundHidden()");
        }
        if let Some(style) = self.style_of(element) {
            out.line(format!(".bernFormStyle(BernStyles.{})", style.name));
        }
        // The room between sections, and none above a plain one
        // that opens the form, which is then the page's heading.
        // The heading may come from a slot: a component, inside a
        // condition.
        fn opens_plain(generator: &Generator<'_>, nodes: &[Node]) -> bool {
            let first = nodes.iter().find(|node| {
                !super::is_side_effect(node)
                    && !super::is_pointer_event(node)
                    && !generator.is_toolbar_only(node)
                    && !matches!(node, Node::Element(child) if child.kind == "Inspector")
            });
            match first {
                Some(Node::Element(child)) => {
                    child.kind == "Section" && child.keyword("style") == Some("plain")
                }
                Some(Node::If(node)) => node
                    .branches
                    .first()
                    .is_some_and(|(_, nodes)| opens_plain(generator, nodes)),
                Some(Node::Component(reference)) => generator
                    .app
                    .component(&reference.component)
                    .is_some_and(|component| {
                        opens_plain(generator, std::slice::from_ref(&component.body))
                    }),
                _ => false,
            }
        }
        let opens_plain = opens_plain(self, &visual_children);
        let (x, y) = (
            self.length(element, "padding_x"),
            self.length(element, "padding_y"),
        );
        if x.is_some() || y.is_some() {
            out.line(format!(
                ".environment(\\.bernFormInsets, BernFormInsets(x: {}, y: {}))",
                x.unwrap_or_else(|| "nil".into()),
                y.unwrap_or_else(|| "nil".into())
            ));
        }
        if element.prop("gap").is_some() || element.prop("row_height").is_some() || opens_plain {
            out.line(format!(
                ".bernFormLayout(gap: {}, rowHeight: {}, heading: {opens_plain})",
                self.length(element, "gap").unwrap_or_else(|| "nil".into()),
                self.length(element, "row_height")
                    .unwrap_or_else(|| "nil".into())
            ));
        }
        if let Some(title) = self.text_prop(element, "title") {
            out.line(format!(".navigationTitle({title})"));
        }
        self.toolbar(out, &element.children, ctx);
        self.emit_background_effect_tree(out, &effects);
    }

    pub(super) fn section(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let mut visual_children = Vec::new();
        let mut effects = Vec::new();
        for node in &element.children {
            if let Node::Element(child) = node
                && super::is_modifier_effect(node)
            {
                effects.push(child);
            } else {
                visual_children.push(node.clone());
            }
        }
        let title = self.text_prop(element, "title");
        let footer = self.text_prop(element, "footer");
        let has_guaranteed_host = title.is_some()
            || footer.is_some()
            || visual_children
                .iter()
                .any(|node| self.is_guaranteed_single_view(node));
        let lift_effects = has_guaranteed_host && !effects.is_empty();
        let children: &[Node] = if lift_effects {
            &visual_children
        } else {
            &element.children
        };
        out.open("SwiftUI.Section {");
        self.nodes(out, children, ctx);
        match (&title, &footer) {
            (None, None) => out.close("}"),
            _ => {
                if let Some(title) = &title {
                    out.close("} header: {");
                    out.indent += 1;
                    out.line(format!(
                        "SwiftUI.Text(verbatim: {title}).bernSectionTitle()"
                    ));
                }
                if let Some(footer) = &footer {
                    out.close("} footer: {");
                    out.indent += 1;
                    out.line(format!(
                        "SwiftUI.Text(verbatim: {footer}).bernSectionFooter()"
                    ));
                }
                out.close("}");
            }
        }
        out.line(if element.keyword("style") == Some("plain") {
            ".bernPlainRows()"
        } else {
            ".modifier(BernFormRows())"
        });
        let (x, y) = (
            self.length(element, "padding_x"),
            self.length(element, "padding_y"),
        );
        if x.is_some() || y.is_some() {
            out.line(format!(
                ".bernRowInsets(x: {}, y: {})",
                x.unwrap_or_else(|| "nil".into()),
                y.unwrap_or_else(|| "nil".into())
            ));
        }
        if lift_effects {
            self.emit_modifier_effects(out, &effects);
        }
    }

    pub(super) fn scroll_view(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let horizontal = element.keyword("axis") == Some("horizontal");
        let axis = if horizontal {
            ".horizontal"
        } else {
            ".vertical"
        };
        let snap = element.keyword("snap");
        let position = self.field(element, "position");
        let scroll_to = element.expr("scroll_to");
        let scroll_key = element.expr("scroll_key");
        let has_scroll_to = scroll_to.is_some() && scroll_key.is_some();
        let browsing = self.field(element, "browsing");
        let page = self.field(element, "page");
        let restore_key = element.expr("restore_key").map(|expr| {
            if expr.ty == Type::Text {
                self.expr(expr)
            } else {
                format!("String(describing: {})", self.expr(expr))
            }
        });
        let wheel_cross = horizontal && element.keyword("wheel") == Some("cross");
        let drag_scroll = element.expr("drag_scroll").filter(|expr| {
            !matches!(
                expr.kind,
                ExprKind::Literal {
                    value: Value::Bool(false)
                }
            )
        });
        let clip = element.expr("clip");
        let clip_may_disable = match clip {
            None => false,
            Some(expr) => !matches!(
                expr.kind,
                ExprKind::Literal {
                    value: Value::Bool(true)
                }
            ),
        };
        let has_interaction = page.is_some() || wheel_cross || drag_scroll.is_some();
        // The scroll view's entrance moves what it scrolls, which
        // mounts with it: it runs on appear.
        let entrance = element
            .keyword("appear")
            .and_then(|_| self.transition_line(element, true));
        let open_center = self.length(element, "open_center");
        // Plain vertical macOS scroll views whose sole child is a direct
        // lowered-list column use a native AppKit `NSScrollView` for short-to-
        // medium collections (<= 80 items) so scrolling stays pure CoreAnimation
        // layer translation without dirtying the enclosing `NSHostingView`.
        let mac_adaptive_count = if self.platform == Platform::Macos
            && !horizontal
            && !clip_may_disable
            && snap.is_none()
            && position.is_none()
            && page.is_none()
            && !has_scroll_to
            && open_center.is_none()
            && restore_key.is_none()
            && browsing.is_none()
            && !has_interaction
            && entrance.is_none()
            && element.number("open_at").is_none()
            && element.keyword("indicators") != Some("mouse")
            && !self.subtree_uses_hoisted_modifiers(&element.children)
        {
            match element.children.as_slice() {
                [Node::Element(col)] if col.kind == "Column" => {
                    self.direct_lowered_list_count_expr(&col.children)
                }
                _ => None,
            }
        } else {
            None
        };
        if let Some(count_expr) = mac_adaptive_count {
            let shows_indicators = element.keyword("indicators") != Some("hidden");
            out.open(format!(
                "BernMacAdaptiveScrollView(showsIndicators: {shows_indicators}, lazy: ({count_expr}) > 80) {{"
            ));
            self.nodes(out, &element.children, ctx);
            out.close("}");
            if clip.is_some() {
                out.line(".clipped()");
            }
            self.toolbar(out, &element.children, ctx);
            return;
        }
        out.open(format!("SwiftUI.ScrollView({axis}) {{"));
        if restore_key.is_some() {
            out.open("SwiftUI.Group {");
        }
        if browsing.is_some() {
            // A background inside the content can find its nearest native
            // scroll ancestor, including in nested scroll views. Group adds
            // no layout; probes of multiple children share one observer.
            out.open("SwiftUI.Group {");
        }
        if has_interaction {
            out.open("SwiftUI.Group {");
        }
        // Where it opens centered: a mark at that fraction of the content,
        // scrolled to the middle once, which SwiftUI keeps within reach.
        if let Some(at) = &open_center {
            out.open(format!(
                "BernOpenCenter(at: {at}, horizontal: {horizontal}) {{"
            ));
        }
        // On a phone or a television, the top of what a vertical scroll
        // view scrolls is where a canvas that bleeds starts filling the
        // room the scroll view keeps above it. Its content is one view in
        // that space: a single element as it is, several in the stack
        // SwiftUI would put them in.
        let marks_top = !horizontal
            && matches!(
                self.platform,
                Platform::Ios | Platform::Tvos | Platform::Watchos
            );
        let one_view = match element.children.as_slice() {
            [Node::Component(_)] => true,
            [Node::Element(child)] => child.kind != "ForEach",
            _ => false,
        };
        let content_space = marks_top.then_some(".coordinateSpace(.named(bernScrollContentSpace))");
        if snap.is_some() || position.is_some() || page.is_some() || has_scroll_to {
            // The items to rest on, page across, and scroll to are those of
            // the layout inside.
            let content_ctx = Ctx {
                snap_level: if snap.is_some() { 2 } else { 0 },
                scroll_items: position.is_some() || page.is_some() || has_scroll_to,
                ..ctx.clone()
            };
            out.open("SwiftUI.Group {");
            self.nodes(out, &element.children, &content_ctx);
            out.close("}");
            if snap.is_some() || position.is_some() {
                out.line(".scrollTargetLayout()");
            }
            if snap.is_some() {
                out.line(".bernSnapContent()");
            }
            if position.is_some() || page.is_some() {
                out.line(".coordinateSpace(.named(bernScrollContentOriginSpace))");
            }
            if let Some(entrance) = &entrance {
                out.line(entrance);
            }
            if let Some(space) = content_space {
                out.line(space);
            }
        } else if entrance.is_some() || marks_top {
            out.open(if marks_top && !one_view {
                "SwiftUI.VStack {"
            } else {
                "SwiftUI.Group {"
            });
            self.nodes(out, &element.children, ctx);
            out.close("}");
            if let Some(entrance) = &entrance {
                out.line(entrance);
            }
            if let Some(space) = content_space {
                out.line(space);
            }
        } else {
            self.nodes(out, &element.children, ctx);
        }
        if open_center.is_some() {
            out.close("}");
        }
        if has_interaction {
            out.close("}");
            out.line(".bernScrollInteractionContent()");
        }
        if browsing.is_some() {
            out.close("}");
            out.line(".bernScrollBrowsingContent()");
        }
        if restore_key.is_some() {
            out.close("}");
            out.line(".bernScrollRestoreContent()");
        }
        out.close("}");
        if let Some(key) = &restore_key {
            out.line(format!(
                ".bernScrollRestore({key}, axis: {axis}, hasPosition: {})",
                position.is_some()
            ));
        }
        if let Some(drag) = drag_scroll {
            out.line(format!(
                ".bernScrollDrag({}, axis: {axis})",
                self.expr(drag)
            ));
        }
        if wheel_cross {
            out.line(".bernScrollWheelCross()");
        }
        if let (Some(target), Some(key)) = (scroll_to, scroll_key) {
            let at = element.number("anchor").unwrap_or(0.5).clamp(0.0, 1.0);
            let anchor = if horizontal {
                format!("UnitPoint(x: {}, y: 0.5)", double(at))
            } else {
                format!("UnitPoint(x: 0.5, y: {})", double(at))
            };
            let arrival = match element.keyword("arrival") {
                Some(_) => {
                    format!(", arrival: {}", crate::style::motion(self.app, "jelly"))
                }
                None => String::new(),
            };
            let has_items = position.is_some() || page.is_some();
            out.line(format!(
                ".bernScrollTo({}, key: {}, anchor: {anchor}, motion: {}{arrival}, hasItems: {has_items})",
                self.expr(target),
                self.expr(key),
                crate::style::motion(self.app, "smooth")
            ));
        }
        if let Some(page) = &page {
            out.line(format!(
                ".bernScrollPage({page}, axis: {axis}, hasPosition: {})",
                position.is_some()
            ));
        }
        if has_interaction {
            out.line(format!(
                ".bernScrollInteraction(axis: {axis}, hasSnap: {}, hasPosition: {}, hasBrowsing: {})",
                snap.is_some(),
                position.is_some(),
                browsing.is_some()
            ));
        }
        if marks_top {
            out.line(".bernScrollTopRoom()");
        }
        if let Some(snap) = snap {
            out.line(format!(
                ".bernSnap(center: {}, axis: {axis})",
                snap == "center"
            ));
        }
        if let Some(position) = position {
            let anchor = match (element.number("anchor"), snap, horizontal) {
                (Some(at), _, true) => format!("UnitPoint(x: {}, y: 0.5)", double(at)),
                (Some(at), _, false) => format!("UnitPoint(x: 0.5, y: {})", double(at)),
                (_, Some("center"), _) => ".center".into(),
                (_, _, true) => ".leading".into(),
                (_, _, false) => ".top".into(),
            };
            let arrival = match element.keyword("arrival") {
                Some(_) => {
                    format!(", arrival: {}", crate::style::motion(self.app, "jelly"))
                }
                None => String::new(),
            };
            out.line(format!(
                ".bernScrollPosition({}, anchor: {anchor}, motion: {}{arrival})",
                self.binding_of(&position),
                crate::style::motion(self.app, "smooth")
            ));
        }
        if let Some(browsing) = browsing {
            out.line(format!(
                ".bernScrollBrowsing({})",
                self.binding_of(&browsing)
            ));
        }
        // A row that scrolls cuts nothing off at its frame by default, as the
        // platform's carousels do: its items' shadows stand around it, and
        // what passes its ends runs on to the screen's. An explicit `clip`
        // overrides that default without disturbing existing unclipped shelves.
        match clip {
            None => {
                if horizontal {
                    out.line(".scrollClipDisabled()");
                }
            }
            Some(expr) => match expr.kind {
                ExprKind::Literal {
                    value: Value::Bool(true),
                } => out.line(".clipped()"),
                ExprKind::Literal {
                    value: Value::Bool(false),
                } => out.line(".scrollClipDisabled()"),
                _ => out.line(format!(".bernScrollClip({})", self.expr(expr))),
            },
        }
        // `.hidden` still shows the bar when macOS is set to show
        // scroll bars always; `.never` does not.
        match element.keyword("indicators") {
            Some("hidden") => out.line(".scrollIndicators(.never)"),
            Some("mouse") => out.line(".bernMouseIndicators()"),
            _ => {}
        }
        // Where it opens: that fraction of the content at the same
        // fraction of the view, without shifting under-sized content away
        // from the leading/top edge.
        if let Some(at) = element.number("open_at") {
            out.line(if horizontal {
                format!(".bernOpenAt(UnitPoint(x: {}, y: 0))", double(at))
            } else {
                format!(".bernOpenAt(UnitPoint(x: 0, y: {}))", double(at))
            });
        }
        self.toolbar(out, &element.children, ctx);
    }

    pub(super) fn preview_list(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        if let (Some(items), Some(template), Some(Prop::Key { name, .. })) = (
            element.expr("items"),
            &element.template,
            element.prop("key"),
        ) {
            let var = member(&template.var);
            out.open(format!(
                "BernPreviewList(items: {}, id: \\.{}, itemHeight: {}, gap: {}, moreHeight: {}) {{ {var} in",
                self.expr(items), member(name),
                double(element.number("item_height").unwrap_or(1.0)),
                double(element.number("gap").unwrap_or(0.0)),
                double(element.number("more_height").unwrap_or(22.0)),
            ));
            let item_ctx = Ctx {
                local_scope_depth: ctx.local_scope_depth + 1,
                in_outline_root: false,
                in_chunk_root: false,
                ..ctx.clone()
            };
            self.nodes(out, &element.children, &item_ctx);
            out.close("}");
        }
    }

    pub(super) fn list(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let view = if element.kind == "List" {
            "List"
        } else {
            "ForEach"
        };
        match (
            element.expr("items"),
            &element.template,
            element.prop("key"),
        ) {
            (Some(items), Some(template), Some(Prop::Key { name, .. })) => {
                let var = member(&template.var);
                out.open(format!(
                    "SwiftUI.{view}({}, id: \\.{}) {{ {var} in",
                    self.expr(items),
                    member(name)
                ));
                out.open("SwiftUI.Group {");
                let item_ctx = Ctx {
                    scroll_items: false,
                    local_scope_depth: ctx.local_scope_depth + 1,
                    in_outline_root: false,
                    in_chunk_root: false,
                    ..ctx.clone()
                };
                self.nodes(out, &element.children, &item_ctx);
                out.close("}");
                out.line(format!(".bernItemKey({var}.{})", member(name)));
                if ctx.scroll_items {
                    out.line(format!(".bernScrollItem({var}.{})", member(name)));
                }
                out.close("}");
                // Items that move, or a list that reflows, animate
                // when the list changes.
                let motion = self.children_motion(&element.children).or_else(|| {
                    element
                        .keyword("reflow")
                        .map(|token| crate::style::motion(self.app, token))
                });
                if let Some(motion) = motion {
                    out.line(format!(
                        ".animation({motion}.animation, value: ({}).map(\\.{}))",
                        self.expr(items),
                        member(name)
                    ));
                }
            }
            _ => {
                out.open(format!("SwiftUI.{view} {{"));
                self.nodes(out, &element.children, ctx);
                out.close("}");
            }
        }
        if element.kind == "List" {
            out.line(".environment(\\.bernInList, true)");
        }
        self.toolbar(out, &element.children, ctx);
    }

    /// Open the owner before the node's accordion, window or motion wrappers.
    pub(super) fn query_scope(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let binding = element.query("query").expect("typed query");
        let data = swift_type(&binding.result);
        let params = if binding.args.is_empty() {
            "[]".to_string()
        } else {
            let encode: Vec<_> = binding
                .args
                .iter()
                .map(|arg| format!("({}).encode(bern: &writer)", self.expr(arg)))
                .collect();
            format!(
                "{{ var writer = BernWriter(); {}; return writer.bytes }}()",
                encode.join("; ")
            )
        };
        let count = match &binding.result {
            Type::List { .. } => format!("{{ (data: {data}) in data.count }}"),
            Type::Optional { .. } => format!("{{ (data: {data}) in data == nil ? 0 : 1 }}"),
            _ => "nil".into(),
        };
        let presented = element
            .query_presentation()
            .map(|e| self.expr(e))
            .unwrap_or_else(|| "true".into());
        out.open(format!(
            "BernQueryScope({data}.self, query: {}, target: {}, params: {params}, presented: {presented}, count: {count}) {{ __bernPhase, __bernRetry in",
            binding.query, self.target(element, ctx)
        ));
    }

    pub(super) fn query(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let (Some(binding), Some(template)) = (element.query("query"), &element.template) else {
            return;
        };
        let data = swift_type(&binding.result);
        let shown = swift_type(&template.ty);
        let framework = |key: &str| format!("BernText.string({})", string(key));
        let loading = self
            .text_prop(element, "loading")
            .unwrap_or_else(|| framework("bern.query.loading"));
        let failed = self
            .text_prop(element, "failed")
            .unwrap_or_else(|| framework("bern.query.failed"));
        let empty = self.text_prop(element, "empty");
        let icon = element.icon("icon").unwrap_or("tray");
        // The declared empty rule: an empty list or a missing optional.
        let shown_body = match &binding.result {
            Type::List { .. } if empty.is_some() => "data.isEmpty ? nil : data",
            _ => "data",
        };
        let (header, body) = element.query_children();
        if let Some(header) = header {
            out.open("BernQueryStatusLayout(active: __bernPhase.needsStatusHeader) {");
            self.nodes(
                out,
                header,
                &Ctx {
                    row: false,
                    flow: false,
                    ..ctx.clone()
                },
            );
            out.close("} content: {");
            out.indent += 1;
        }
        out.open("BernQueryView(phase: __bernPhase, retry: __bernRetry,");
        out.line(format!(
            "loading: {loading}, empty: {}, emptyIcon: {}, failed: {failed},",
            empty.unwrap_or_else(|| "nil".into()),
            string(icon)
        ));
        out.line(format!(
            "shown: {{ (data: {data}) -> {shown}? in {shown_body} }}"
        ));
        if let Some(skeleton_nodes) = &element.skeleton {
            out.close(") {");
            out.indent += 1;
            self.nodes(out, skeleton_nodes, ctx);
            out.close(format!("}} content: {{ {} in", member(&template.var)));
            out.indent += 1;
            self.nodes(out, body, ctx);
            out.close("}");
        } else {
            out.close(format!(") {{ {} in", member(&template.var)));
            out.indent += 1;
            self.nodes(out, body, ctx);
            out.close("}");
        }
        if header.is_some() {
            out.close("}");
        }
    }

    /// One closure per layout size; `BernAdaptive` picks one by the
    /// available width and the breakpoint from `[layouts]`.
    pub(super) fn adaptive(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let target = if element.id.is_some() {
            self.target(element, ctx)
        } else {
            "nil".into()
        };
        let layouts: Vec<(&str, &Element)> = element
            .children
            .iter()
            .filter_map(|node| match node {
                Node::Element(layout) => layout.keyword("size").map(|size| (size, layout)),
                _ => None,
            })
            .collect();
        let declared: Vec<String> = layouts.iter().map(|(size, _)| string(size)).collect();
        out.open(format!(
            "BernAdaptive(breakpoints: bernAppBreakpoints, declared: [{}], target: {target}) {{ bernSize in",
            declared.join(", ")
        ));
        out.open("switch bernSize {");
        for (size, layout) in &layouts {
            if *size == "expanded" {
                continue;
            }
            out.open(format!("case {}:", string(size)));
            self.nodes(out, &layout.children, ctx);
            out.indent -= 1;
        }
        // The expanded layout is always declared, but on a television only
        // the `tv` layout is built.
        out.open("default:");
        if let Some((_, expanded)) = layouts.iter().find(|(size, _)| *size == "expanded") {
            self.nodes(out, &expanded.children, ctx);
        } else {
            out.line("SwiftUI.EmptyView()");
        }
        out.indent -= 1;
        out.close("}");
        out.close("}");
    }
}

/// Whether a layer is a canvas without a size, the stack's backdrop,
/// directly or through a condition or repetition.
fn has_backdrop_layer(nodes: &[Node]) -> bool {
    nodes.iter().any(|node| match node {
        Node::Element(element) => {
            (element.kind == "Canvas"
                && element.prop("width").is_none()
                && element.prop("height").is_none())
                || (element.kind == "ForEach" && has_backdrop_layer(&element.children))
        }
        Node::If(node) => {
            node.branches
                .iter()
                .any(|(_, body)| has_backdrop_layer(body))
                || has_backdrop_layer(&node.otherwise)
        }
        Node::IfLet(node) => has_backdrop_layer(&node.then) || has_backdrop_layer(&node.otherwise),
        Node::Match(node) => node.arms.iter().any(|arm| has_backdrop_layer(&arm.body)),
        Node::Component(_) => false,
    })
}

/// Whether a layer is a rail or a canvas without a size, which take the
/// size of the other layers. Conditions and repetitions do not introduce a
/// layout container: such layers in them still overlay the other layers of
/// the surrounding Stack.
fn has_rail_layer(nodes: &[Node]) -> bool {
    nodes.iter().any(|node| match node {
        Node::Element(element) => {
            element.kind == "Rail"
                || (element.kind == "Canvas"
                    && element.prop("width").is_none()
                    && element.prop("height").is_none())
                || (element.kind == "ForEach" && has_rail_layer(&element.children))
        }
        Node::If(node) => {
            node.branches.iter().any(|(_, body)| has_rail_layer(body))
                || has_rail_layer(&node.otherwise)
        }
        Node::IfLet(node) => has_rail_layer(&node.then) || has_rail_layer(&node.otherwise),
        Node::Match(node) => node.arms.iter().any(|arm| has_rail_layer(&arm.body)),
        Node::Component(_) => false,
    })
}

/// SwiftUI's alignment for a `Stack`'s `align`.
/// The frame of an element written directly in a window, which starts at
/// the window's top leading corner: a column without a width spans the
/// window's width, its alignment placing its items across it, and a stack
/// without a size fills the window, its alignment placing its layers there.
pub(super) fn window_frame(element: &Element) -> Option<String> {
    match element.kind.as_str() {
        "Column" if element.prop("width").is_none() => Some(format!(
            ".frame(maxWidth: .infinity, alignment: {})",
            match element.keyword("align") {
                Some("center") => ".center",
                Some("trailing") => ".trailing",
                _ => ".leading",
            }
        )),
        // `under_bars` fills the window already.
        "Stack"
            if element.prop("width").is_none()
                && element.prop("height").is_none()
                && element.keyword("under_bars") != Some("true") =>
        {
            Some(format!(
                ".frame(maxWidth: .infinity, maxHeight: .infinity, alignment: {})",
                stack_alignment(element.keyword("align"))
            ))
        }
        _ => None,
    }
}

impl Generator<'_> {
    /// The window frame of a component's body, through the components it
    /// is made of.
    pub(super) fn window_body(&self, body: &Node) -> Option<String> {
        match body {
            Node::Element(element) => window_frame(element),
            Node::Component(reference) => {
                self.window_body(&self.app.component(&reference.component)?.body)
            }
            _ => None,
        }
    }
}

fn stack_alignment(align: Option<&str>) -> &'static str {
    match align {
        Some("top_leading") => ".topLeading",
        Some("top") => ".top",
        Some("top_trailing") => ".topTrailing",
        Some("leading") => ".leading",
        Some("trailing") => ".trailing",
        Some("bottom_leading") => ".bottomLeading",
        Some("bottom") => ".bottom",
        Some("bottom_trailing") => ".bottomTrailing",
        _ => ".center",
    }
}
