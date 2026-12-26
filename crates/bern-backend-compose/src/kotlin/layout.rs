//! Layout containers: stacks, layers, rails, grids, scroll views,
//! forms, repetitions, queries and adaptive layouts.

use super::values::{decode, encode, kotlin_type};
use super::{Ctx, Generator, Out, Scope};
use crate::names::{double, float, member, string};
use bern_ir::{Element, ExprKind, LayoutSize, Node, Prop};
use bern_protocol::{Type, Value};
use std::collections::HashSet;

impl Generator<'_> {
    /// The direct children of a container: with `stagger`, those that
    /// appear take turns on the container's clock.
    fn children(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        match element.number("stagger") {
            Some(step) => {
                out.open(format!(
                    "BernStaggered(rememberBernStagger({})) {{",
                    double(step)
                ));
                let turns = Ctx {
                    stagger: true,
                    ..ctx.clone()
                };
                self.nodes(out, &element.children, &turns);
                out.close("}");
            }
            None => self.nodes(out, &element.children, ctx),
        }
    }

    /// `.padding(…)` of a container: `padding` on every edge, `padding_x`
    /// and `padding_y` in its place across and along.
    /// Whether these fill the height they are given, as a vertical scroll view
    /// does, also inside stacks, columns, rows, conditions and components.
    pub(super) fn fills_height(&self, nodes: &[Node], seen: &mut HashSet<String>) -> bool {
        nodes.iter().any(|node| match node {
            Node::Element(element) => self.element_fills_height(element, seen),
            Node::Component(reference) => {
                seen.insert(reference.component.clone())
                    && self
                        .app
                        .component(&reference.component)
                        .is_some_and(|component| {
                            self.fills_height(std::slice::from_ref(&component.body), seen)
                        })
            }
            Node::If(branch) => {
                branch
                    .branches
                    .iter()
                    .any(|(_, nodes)| self.fills_height(nodes, seen))
                    || self.fills_height(&branch.otherwise, seen)
            }
            Node::IfLet(branch) => {
                self.fills_height(&branch.then, seen) || self.fills_height(&branch.otherwise, seen)
            }
            Node::Match(choice) => choice
                .arms
                .iter()
                .any(|arm| self.fills_height(&arm.body, seen)),
        })
    }

    pub(super) fn element_fills_height(
        &self,
        element: &Element,
        seen: &mut HashSet<String>,
    ) -> bool {
        if element.prop("height").is_some() {
            return false;
        }
        match element.kind.as_str() {
            "ScrollView" => element.keyword("axis") != Some("horizontal"),
            "Table" | "SplitPane" | "PreviewList" | "List" => true,
            "Stack" | "Column" | "Row" | "Drop" | "Adaptive" | "Layout" | "Refreshable"
            | "Query" | "FocusRegion" | "WindowDragArea" | "Navigation" | "ForEach" => {
                self.fills_height(&element.children, seen)
            }
            _ => false,
        }
    }

    /// Whether `nodes` stretch horizontally across the room a row gives them:
    /// fields, sliders, scroll views, tables, horizontal rails, filling
    /// buttons, rows with a spacer, and containers or components holding them.
    pub(super) fn fills_width(&self, nodes: &[Node], seen: &mut HashSet<String>) -> bool {
        nodes.iter().any(|node| match node {
            Node::Element(element) => self.element_fills_width(element, seen),
            Node::Component(reference) => {
                seen.insert(reference.component.clone())
                    && self
                        .app
                        .component(&reference.component)
                        .is_some_and(|component| {
                            self.fills_width(std::slice::from_ref(&component.body), seen)
                        })
            }
            Node::If(branch) => {
                branch
                    .branches
                    .iter()
                    .any(|(_, nodes)| self.fills_width(nodes, seen))
                    || self.fills_width(&branch.otherwise, seen)
            }
            Node::IfLet(branch) => {
                self.fills_width(&branch.then, seen) || self.fills_width(&branch.otherwise, seen)
            }
            Node::Match(choice) => choice
                .arms
                .iter()
                .any(|arm| self.fills_width(&arm.body, seen)),
        })
    }

    pub(super) fn element_fills_width(
        &self,
        element: &Element,
        seen: &mut HashSet<String>,
    ) -> bool {
        if element.prop("width").is_some() && element.keyword("width") != Some("fill") {
            return false;
        }
        if element.keyword("width") == Some("fill") {
            return true;
        }
        match element.kind.as_str() {
            "TextInput" | "Search" | "ScrollView" | "Table" | "ShortcutInput" | "SplitPane"
            | "Flow" | "Grid" => true,
            "Slider" => element.keyword("axis") != Some("vertical"),
            "Picker" => element.keyword("style") == Some("segmented"),
            "Rail" => element.keyword("axis") != Some("vertical"),
            "Video" => element.keyword("sizing") == Some("fill"),
            "Marquee" => element.keyword("mode") == Some("overflow"),
            "Row" => {
                has_direct_spacer(&element.children) || self.fills_width(&element.children, seen)
            }
            "Column" | "ForEach" | "Drop" | "Adaptive" | "Layout" | "Refreshable" => {
                self.fills_width(&element.children, seen)
            }
            "Stack" => {
                let non_backdrop: Vec<&Node> = element
                    .children
                    .iter()
                    .filter(|node| !is_backdrop_layer(node))
                    .collect();
                if non_backdrop.is_empty() {
                    false
                } else {
                    non_backdrop
                        .into_iter()
                        .any(|node| self.fills_width(std::slice::from_ref(node), seen))
                }
            }
            "Button" => self.fills_width(&element.children, seen),
            _ => false,
        }
    }

    /// Whether `nodes` stretch horizontally only through `Spacer`s inside them:
    /// what they hold still has a natural width of its own, so beside a spacer
    /// of an enclosing row they keep that width first and only share what is
    /// left.
    pub(super) fn spaced_width(&self, nodes: &[Node], seen: &mut HashSet<String>) -> bool {
        self.spaced_width_in(nodes, false, seen)
    }

    pub(super) fn element_spaced_width(
        &self,
        element: &Element,
        seen: &mut HashSet<String>,
    ) -> bool {
        if element.prop("width").is_some() {
            return false;
        }
        match element.kind.as_str() {
            "Row" => self.spaced_width_in(&element.children, true, seen),
            "Column" | "ForEach" | "Drop" | "Layout" | "Refreshable" => {
                self.spaced_width_in(&element.children, false, seen)
            }
            "Stack" => {
                let non_backdrop: Vec<&Node> = element
                    .children
                    .iter()
                    .filter(|node| !is_backdrop_layer(node))
                    .collect();
                if non_backdrop.is_empty() {
                    false
                } else {
                    self.spaced_width_among(&non_backdrop, false, seen)
                }
            }
            _ => false,
        }
    }

    fn node_spaced_width(&self, node: &Node, seen: &mut HashSet<String>) -> bool {
        match node {
            Node::Element(element) => self.element_spaced_width(element, seen),
            Node::Component(reference) => {
                if !seen.insert(reference.component.clone()) {
                    return false;
                }
                let result = self
                    .app
                    .component(&reference.component)
                    .is_some_and(|component| self.node_spaced_width(&component.body, seen));
                seen.remove(&reference.component);
                result
            }
            Node::If(branch) => {
                let arms: Vec<&Node> = branch
                    .branches
                    .iter()
                    .flat_map(|(_, body)| body.iter())
                    .chain(branch.otherwise.iter())
                    .collect();
                self.spaced_width_among(&arms, false, seen)
            }
            Node::IfLet(branch) => {
                let arms: Vec<&Node> = branch.then.iter().chain(branch.otherwise.iter()).collect();
                self.spaced_width_among(&arms, false, seen)
            }
            Node::Match(choice) => {
                let arms: Vec<&Node> = choice.arms.iter().flat_map(|arm| arm.body.iter()).collect();
                self.spaced_width_among(&arms, false, seen)
            }
        }
    }

    fn spaced_width_in(&self, nodes: &[Node], in_row: bool, seen: &mut HashSet<String>) -> bool {
        let refs: Vec<&Node> = nodes.iter().collect();
        self.spaced_width_among(&refs, in_row, seen)
    }

    fn spaced_width_among(
        &self,
        nodes: &[&Node],
        in_row: bool,
        seen: &mut HashSet<String>,
    ) -> bool {
        let mut spaced = false;
        for node in nodes {
            match node {
                Node::Element(element) if element.kind == "Spacer" => {
                    spaced = spaced || in_row;
                }
                Node::Element(element) if element.kind == "ForEach" && in_row => {
                    if self.fills_width(&element.children, &mut HashSet::new())
                        || has_direct_spacer(&element.children)
                    {
                        if !self.spaced_width_in(&element.children, true, seen) {
                            return false;
                        }
                        spaced = true;
                    }
                }
                Node::If(branch) => {
                    if self.fills_width(std::slice::from_ref(*node), &mut HashSet::new())
                        || (in_row && has_direct_spacer(std::slice::from_ref(*node)))
                    {
                        let arms: Vec<&Node> = branch
                            .branches
                            .iter()
                            .flat_map(|(_, body)| body.iter())
                            .chain(branch.otherwise.iter())
                            .collect();
                        if !self.spaced_width_among(&arms, in_row, seen) {
                            return false;
                        }
                        spaced = true;
                    }
                }
                Node::IfLet(branch) => {
                    if self.fills_width(std::slice::from_ref(*node), &mut HashSet::new())
                        || (in_row && has_direct_spacer(std::slice::from_ref(*node)))
                    {
                        let arms: Vec<&Node> =
                            branch.then.iter().chain(branch.otherwise.iter()).collect();
                        if !self.spaced_width_among(&arms, in_row, seen) {
                            return false;
                        }
                        spaced = true;
                    }
                }
                Node::Match(choice) => {
                    if self.fills_width(std::slice::from_ref(*node), &mut HashSet::new())
                        || (in_row && has_direct_spacer(std::slice::from_ref(*node)))
                    {
                        let arms: Vec<&Node> =
                            choice.arms.iter().flat_map(|arm| arm.body.iter()).collect();
                        if !self.spaced_width_among(&arms, in_row, seen) {
                            return false;
                        }
                        spaced = true;
                    }
                }
                _ => {
                    if self.fills_width(std::slice::from_ref(*node), &mut HashSet::new()) {
                        if !self.node_spaced_width(node, seen) {
                            return false;
                        }
                        spaced = true;
                    }
                }
            }
        }
        spaced
    }

    /// Whether `element` is weighted directly on a `BernRow` when emitted in
    /// `Scope::Row`.
    pub(super) fn element_weighted_in_row(&self, element: &Element) -> bool {
        element.kind == "Spacer" || self.element_fills_width(element, &mut HashSet::new())
    }

    /// Whether `nodes` give up horizontal width in a narrow row: text,
    /// text-showing labels, and unweighted containers or components holding
    /// them, but never interactive controls or explicitly sized boxes.
    pub(super) fn yields_width(&self, nodes: &[Node], seen: &mut HashSet<String>) -> bool {
        nodes.iter().any(|node| match node {
            Node::Element(element) => self.element_yields_width(element, seen),
            Node::Component(reference) => {
                seen.insert(reference.component.clone())
                    && self
                        .app
                        .component(&reference.component)
                        .is_some_and(|component| {
                            !self.fills_width(
                                std::slice::from_ref(&component.body),
                                &mut HashSet::new(),
                            ) && self.yields_width(std::slice::from_ref(&component.body), seen)
                        })
            }
            Node::If(branch) => {
                branch
                    .branches
                    .iter()
                    .any(|(_, nodes)| self.yields_width(nodes, seen))
                    || self.yields_width(&branch.otherwise, seen)
            }
            Node::IfLet(branch) => {
                self.yields_width(&branch.then, seen) || self.yields_width(&branch.otherwise, seen)
            }
            Node::Match(choice) => choice
                .arms
                .iter()
                .any(|arm| self.yields_width(&arm.body, seen)),
        })
    }

    pub(super) fn element_yields_width(
        &self,
        element: &Element,
        seen: &mut HashSet<String>,
    ) -> bool {
        if element.prop("width").is_some() || self.element_weighted_in_row(element) {
            return false;
        }
        match element.kind.as_str() {
            "Text" => true,
            "Label" => element.keyword("display") != Some("icon"),
            "Column" | "Row" | "Stack" | "ForEach" => self.yields_width(&element.children, seen),
            _ => false,
        }
    }

    /// Whether a yielding `Row` child declares `lines` truncation (directly or
    /// in its content), so it gives way before unclamped short tags do.
    pub(super) fn ellipsizes_width(&self, nodes: &[Node], seen: &mut HashSet<String>) -> bool {
        nodes.iter().any(|node| match node {
            Node::Element(element) => self.element_ellipsizes_width(element, seen),
            Node::Component(reference) => {
                seen.insert(reference.component.clone())
                    && self
                        .app
                        .component(&reference.component)
                        .is_some_and(|component| {
                            !self.fills_width(
                                std::slice::from_ref(&component.body),
                                &mut HashSet::new(),
                            ) && self.ellipsizes_width(std::slice::from_ref(&component.body), seen)
                        })
            }
            Node::If(branch) => {
                branch
                    .branches
                    .iter()
                    .any(|(_, nodes)| self.ellipsizes_width(nodes, seen))
                    || self.ellipsizes_width(&branch.otherwise, seen)
            }
            Node::IfLet(branch) => {
                self.ellipsizes_width(&branch.then, seen)
                    || self.ellipsizes_width(&branch.otherwise, seen)
            }
            Node::Match(choice) => choice
                .arms
                .iter()
                .any(|arm| self.ellipsizes_width(&arm.body, seen)),
        })
    }

    pub(super) fn element_ellipsizes_width(
        &self,
        element: &Element,
        seen: &mut HashSet<String>,
    ) -> bool {
        if element.prop("width").is_some() || self.element_weighted_in_row(element) {
            return false;
        }
        match element.kind.as_str() {
            "Text" => element.number("lines").is_some_and(|lines| lines > 0.0),
            "Column" | "Row" | "Stack" | "ForEach" => {
                self.ellipsizes_width(&element.children, seen)
            }
            _ => false,
        }
    }

    fn padding(&self, element: &Element) -> String {
        let all = self.length(element, "padding");
        let x = self.length(element, "padding_x");
        let y = self.length(element, "padding_y");
        match (all, x, y) {
            (None, None, None) => String::new(),
            (Some(all), None, None) => format!(".padding({all})"),
            (all, x, y) => {
                let zero = || "0.dp".to_string();
                format!(
                    ".padding(horizontal = {}, vertical = {})",
                    x.or_else(|| all.clone()).unwrap_or_else(zero),
                    y.or(all).unwrap_or_else(zero)
                )
            }
        }
    }

    /// The upper width cap of a `Column` or `Row` (`max_width`), or `None` when
    /// omitted or statically `<= 0`. Dynamic values `<= 0` evaluate to
    /// `Dp.Unspecified` so width stays uncapped.
    fn max_width_dp(&self, element: &Element) -> Option<String> {
        match element.prop("max_width")? {
            Prop::Number { value } => {
                (value.is_finite() && *value > 0.0).then(|| format!("{}.dp", float(*value)))
            }
            Prop::Expr { .. } => self.length(element, "max_width").map(|dp| {
                format!(
                    "{dp}.let {{ if (it.value.isFinite() && it > 0.dp) it else Dp.Unspecified }}"
                )
            }),
            _ => None,
        }
    }

    /// `.width(…)`, `.widthIn(max = …)` and `.height(…)` of a container that
    /// declares them.
    fn size_modifiers(&self, element: &Element) -> String {
        let mut modifiers = String::new();
        if let Some(width) = self.length(element, "width") {
            modifiers.push_str(&format!(".width({width})"));
        }
        if let Some(max_width) = self.max_width_dp(element) {
            modifiers.push_str(&format!(".widthIn(max = {max_width})"));
        }
        if let Some(height) = self.length(element, "height") {
            modifiers.push_str(&format!(".height({height})"));
        }
        modifiers
    }

    /// The share of the column or row it stands in that a `Column` or `Row`
    /// takes there.
    pub(super) fn line_flex(&self, element: &Element, ctx: &Ctx) -> String {
        let column = element.kind == "Column";
        // A column in a column (a row in a row) holding a spacer takes the
        // room its siblings leave, as on the other targets, instead of all
        // of it: a foot after it stays on screen.
        let spaced = element
            .prop(if column { "height" } else { "width" })
            .is_none()
            && !ctx.scroll_content
            && has_direct_spacer(&element.children);
        // A column or row holding something that fills vertically (a scroll
        // view, table, split pane, or nested container/component holding one)
        // takes the bounded vertical room of its enclosing column or host so
        // inner scroll views keep bounded height and trailing siblings stay
        // on screen, while ordinary auto-sized columns stay content-wrapped.
        let fills_col = !ctx.scroll_content
            && element.prop("height").is_none()
            && self.fills_height(&element.children, &mut HashSet::new());
        // The root of a component does so in the column or row the
        // component is called in.
        // So does a column or row in a row around a slider, a field or a
        // spaced row: they take all they are given, and what follows would
        // get nothing.
        let fills_row = ctx.scope == Scope::Row
            && element.prop("width").is_none()
            && self.element_fills_width(element, &mut HashSet::new());
        let keeps_row = (fills_row || (!column && spaced))
            && self.element_spaced_width(element, &mut HashSet::new());
        let max_width = self.max_width_dp(element);
        match ctx.scope {
            Scope::Column => {
                if fills_col || (column && spaced) {
                    ".weight(1f)".into()
                } else {
                    String::new()
                }
            }
            Scope::Row => {
                if fills_row || (!column && spaced) {
                    let mut modifier = String::from(".weight(1f)");
                    if keeps_row {
                        modifier.push_str(".bernRowKeeps()");
                    }
                    if let Some(max_w) = &max_width {
                        modifier.push_str(&format!(".bernRowMaxWidth({max_w})"));
                    }
                    if fills_col {
                        modifier.push_str(".fillMaxHeight()");
                    }
                    modifier
                } else if fills_col {
                    ".fillMaxHeight()".into()
                } else {
                    String::new()
                }
            }
            Scope::Other | Scope::Flow => {
                let mut modifier = match (column, fills_col, spaced, keeps_row) {
                    (false, true, true, true) => {
                        String::from(".bernFlexible(keeps = true).fillMaxHeight()")
                    }
                    (false, true, true, false) => String::from(".bernFlexible().fillMaxHeight()"),
                    (_, true, _, _) => String::from(".bernFlexible(row = false).fillMaxHeight()"),
                    (true, false, true, _) => String::from(".bernFlexible(row = false)"),
                    (false, false, true, true) => {
                        String::from(".bernFlexible(column = false, keeps = true)")
                    }
                    (false, false, true, false) => String::from(".bernFlexible(column = false)"),
                    _ => String::new(),
                };
                if !column
                    && spaced
                    && let Some(max_w) = &max_width
                {
                    modifier.push_str(&format!(".bernFlexibleMaxWidth({max_w})"));
                }
                modifier
            }
        }
    }

    pub(super) fn column_or_row(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let column = element.kind == "Column";
        let gap_dp = self.length(element, "gap").unwrap_or_else(|| "8.dp".into());
        let modifier = format!(
            "Modifier{}{}{}{}",
            self.line_flex(element, ctx),
            self.reflow(element),
            self.size_modifiers(element),
            self.padding(element)
        );
        if column {
            let alignment = match element.keyword("align") {
                Some("center") => "Alignment.CenterHorizontally",
                Some("trailing") => "Alignment.End",
                _ => "Alignment.Start",
            };
            out.open(format!(
                "Column({modifier}, verticalArrangement = Arrangement.spacedBy({gap_dp}), horizontalAlignment = {alignment}) {{"
            ));
            let inner = Ctx {
                scroll_content: ctx.scroll_content && element.prop("height").is_none(),
                ..ctx.within(Scope::Column)
            };
            self.children(out, element, &inner);
        } else {
            let alignment = match element.keyword("align") {
                Some("top") | Some("baseline") => "Alignment.Top",
                Some("bottom") => "Alignment.Bottom",
                _ => "Alignment.CenterVertically",
            };
            if let Some(each) = bern_ir::lazy_row_items(element) {
                return self.lazy_row(out, element, each, &gap_dp, alignment, &modifier, ctx);
            }
            out.open(format!(
                "BernRow({modifier}, gap = {gap_dp}, verticalAlignment = {alignment}) {{"
            ));
            let row = Ctx {
                baseline: element.keyword("align") == Some("baseline"),
                fold_row_spacer: bern_ir::can_fold_row_spacer(&element.children),
                overflow: element.prop("height").map(|_| alignment),
                ..ctx.within(Scope::Row)
            };
            self.children(out, element, &row);
        }
        out.close("}");
    }

    /// A row of one `ForEach`, which in a horizontal scroll view composes
    /// only the items near what is in sight (`BernLazyRow`).
    #[allow(clippy::too_many_arguments)]
    fn lazy_row(
        &self,
        out: &mut Out,
        row: &Element,
        each: &Element,
        gap: &str,
        alignment: &str,
        modifier: &str,
        ctx: &Ctx,
    ) {
        let (Some(items), Some(template), Some(Prop::Key { name, .. })) =
            (each.expr("items"), &each.template, each.prop("key"))
        else {
            return;
        };
        let var = member(&template.var);
        let key = format!("{var}.{}", member(name));
        let mut inner = ctx.within(Scope::Other);
        inner.key = Some(key.clone());
        let stagger = each.number("stagger").or_else(|| row.number("stagger"));
        if let Some(step) = stagger {
            inner.stagger = true;
            out.open(format!(
                "BernStaggered(rememberBernStagger({})) {{",
                double(step)
            ));
        }
        out.open(format!(
            "BernLazyRow({}, key = {{ {var} -> BernKey.of({key}) }}, gap = {gap}, verticalAlignment = {alignment}, modifier = {modifier}) {{ {var} ->",
            self.expr(items)
        ));
        out.open(format!(
            "CompositionLocalProvider(LocalBernItemKeys provides LocalBernItemKeys.current + \"[${{{key}}}]\") {{"
        ));
        if ctx.scroll_items {
            inner.scroll_items = false;
            out.open(format!("Box(Modifier.bernScrollItem({key})) {{"));
            self.nodes(out, &each.children, &inner);
            out.close("}");
        } else {
            self.nodes(out, &each.children, &inner);
        }
        out.close("}");
        out.close("}");
        if stagger.is_some() {
            out.close("}");
        }
    }

    /// The window room of a component's body, through the components and
    /// conditions it is made of.
    pub(super) fn window_body(&self, body: &Node) -> Option<String> {
        match body {
            Node::Element(element) => window_box(element),
            Node::Component(reference) => {
                self.window_body(&self.app.component(&reference.component)?.body)
            }
            // A condition: each branch is written in the window as well.
            Node::If(node) => self.window_branches(
                node.branches
                    .iter()
                    .map(|(_, body)| body.as_slice())
                    .chain([node.otherwise.as_slice()]),
            ),
            Node::IfLet(node) => {
                self.window_branches([node.then.as_slice(), node.otherwise.as_slice()].into_iter())
            }
            Node::Match(node) => {
                self.window_branches(node.arms.iter().map(|arm| arm.body.as_slice()))
            }
        }
    }

    /// The room of branches written in a window: theirs when they agree,
    /// else the whole window, which each branch then fills.
    fn window_branches<'a>(&self, branches: impl Iterator<Item = &'a [Node]>) -> Option<String> {
        let rooms: Vec<Option<String>> = branches
            .map(|body| match body {
                [node] => self.window_body(node),
                _ => None,
            })
            .collect();
        match rooms.first() {
            Some(first) if rooms.iter().all(|room| room == first) => first.clone(),
            _ if rooms.iter().any(Option::is_some) => Some(
                "Box(Modifier.fillMaxSize(), contentAlignment = Alignment.TopStart, propagateMinConstraints = true) {"
                    .into(),
            ),
            _ => None,
        }
    }

    /// The flex modifier a stack takes in its enclosing column, row, or host.
    /// In a row, a stack around a field takes the remaining width, as the
    /// field would on its own. In a column or another host (such as a
    /// component root or transition wrapper), a stack around a height-filling
    /// descendant takes the bounded vertical room it is given so inner scroll
    /// views stay scrollable and trailing siblings stay on screen.
    pub(super) fn stack_flex(&self, element: &Element, ctx: &Ctx) -> &'static str {
        if element.keyword("under_bars") == Some("true") {
            return "";
        }
        let fills_w = element.prop("width").is_none()
            && self.element_fills_width(element, &mut HashSet::new());
        let keeps_w = fills_w && self.element_spaced_width(element, &mut HashSet::new());
        let fills_h = !ctx.scroll_content
            && element.prop("height").is_none()
            && self.fills_height(&element.children, &mut HashSet::new());
        match ctx.scope {
            Scope::Row if fills_w && keeps_w && fills_h => {
                ".weight(1f).bernRowKeeps().fillMaxHeight()"
            }
            Scope::Row if fills_w && keeps_w => ".weight(1f).bernRowKeeps()",
            Scope::Row if fills_w && fills_h => ".weight(1f).fillMaxHeight()",
            Scope::Row if fills_w => ".weight(1f)",
            Scope::Row if fills_h => ".fillMaxHeight()",
            Scope::Column if fills_h => ".weight(1f)",
            Scope::Other | Scope::Flow if fills_h && fills_w && keeps_w => {
                ".bernFlexible(keeps = true).fillMaxHeight()"
            }
            Scope::Other | Scope::Flow if fills_h && fills_w => ".bernFlexible().fillMaxHeight()",
            Scope::Other | Scope::Flow if fills_h => ".bernFlexible(row = false).fillMaxHeight()",
            _ => "",
        }
    }

    /// The share of the row or column it stands in that an element takes
    /// there, which a box around it takes in its place.
    pub(super) fn element_flex(&self, element: &Element, ctx: &Ctx) -> String {
        if matches!(element.kind.as_str(), "Column" | "Row") {
            return self.line_flex(element, ctx);
        }
        let flex: &'static str = match element.kind.as_str() {
            "Stack" => self.stack_flex(element, ctx),
            "Button" => {
                let fills = element.keyword("width") == Some("fill");
                let content: Vec<Node> = element.content().cloned().collect();
                if (fills || super::controls::widens(&content)) && ctx.scope == Scope::Row {
                    ".weight(1f)"
                } else {
                    ""
                }
            }
            "TextInput" | "Search" if ctx.scope == Scope::Row => ".weight(1f)",
            "Slider" => {
                let vertical = element.keyword("axis") == Some("vertical");
                if (vertical
                    && ctx.scope == Scope::Column
                    && !ctx.scroll_content
                    && element.prop("height").is_none())
                    || (!vertical && ctx.scope == Scope::Row)
                {
                    ".weight(1f)"
                } else {
                    ""
                }
            }
            "ScrollView" => {
                let horizontal = element.keyword("axis") == Some("horizontal");
                match (ctx.scope, horizontal) {
                    (Scope::Row, _) => ".weight(1f)",
                    (Scope::Column, false) if !ctx.scroll_content => ".weight(1f)",
                    (Scope::Other | Scope::Flow, true) => ".bernFlexible(column = false)",
                    (Scope::Other | Scope::Flow, false) if !ctx.scroll_content => {
                        ".bernFlexible().fillMaxHeight()"
                    }
                    _ => "",
                }
            }
            "Table" => match ctx.scope {
                Scope::Column if !ctx.scroll_content => ".weight(1f)",
                Scope::Row => ".weight(1f)",
                Scope::Other | Scope::Flow if !ctx.scroll_content => {
                    ".bernFlexible().fillMaxHeight()"
                }
                _ => "",
            },
            "SplitPane" => match ctx.scope {
                Scope::Column if !ctx.scroll_content => ".weight(1f)",
                Scope::Row => ".weight(1f)",
                Scope::Other | Scope::Flow if !ctx.scroll_content => {
                    ".bernFlexible().fillMaxHeight()"
                }
                _ => "",
            },
            "Drop" | "Adaptive" | "Refreshable" => {
                let fills_h = !ctx.scroll_content
                    && self.fills_height(&element.children, &mut HashSet::new());
                let fills_w = self.fills_width(&element.children, &mut HashSet::new());
                let keeps_w = fills_w && self.element_spaced_width(element, &mut HashSet::new());
                match ctx.scope {
                    Scope::Column if fills_h => ".weight(1f)",
                    Scope::Row if fills_w && keeps_w && fills_h => {
                        ".weight(1f).bernRowKeeps().fillMaxHeight()"
                    }
                    Scope::Row if fills_w && keeps_w => ".weight(1f).bernRowKeeps()",
                    Scope::Row if fills_w && fills_h => ".weight(1f).fillMaxHeight()",
                    Scope::Row if fills_w => ".weight(1f)",
                    Scope::Row if fills_h => ".fillMaxHeight()",
                    Scope::Other | Scope::Flow if fills_h && fills_w && keeps_w => {
                        ".bernFlexible(keeps = true).fillMaxHeight()"
                    }
                    Scope::Other | Scope::Flow if fills_h && fills_w => {
                        ".bernFlexible().fillMaxHeight()"
                    }
                    Scope::Other | Scope::Flow if fills_h => {
                        ".bernFlexible(row = false).fillMaxHeight()"
                    }
                    _ => "",
                }
            }
            "PreviewList" if ctx.scope == Scope::Column && !ctx.scroll_content => ".weight(1f)",
            "Accordion"
                if element.prop("height").is_none()
                    && ctx.scope == Scope::Column
                    && !ctx.scroll_content =>
            {
                ".weight(1f)"
            }
            "Rail" => {
                let vertical = element.keyword("axis") == Some("vertical");
                let fills = Self::rail_fills(element);
                let aligned = ctx.layer && !fills && ctx.sized_layers;
                if !(ctx.layer && fills)
                    && !aligned
                    && matches!(
                        (ctx.scope, vertical),
                        (Scope::Row, false) | (Scope::Column, true)
                    )
                {
                    ".weight(1f)"
                } else {
                    ""
                }
            }
            "Spacer" if matches!(ctx.scope, Scope::Row | Scope::Column | Scope::Flow) => {
                ".weight(1f)"
            }
            "Marquee" if element.keyword("mode") == Some("overflow") && ctx.scope == Scope::Row => {
                ".weight(1f)"
            }
            _ => "",
        };
        flex.into()
    }

    pub(super) fn stack(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        self.stack_with(out, element, ctx, &|out, el, layers| {
            self.children(out, el, layers);
        });
    }

    pub(super) fn stack_with(
        &self,
        out: &mut Out,
        element: &Element,
        ctx: &Ctx,
        render_children: &dyn Fn(&mut Out, &Element, &Ctx),
    ) {
        let alignment = stack_alignment(element.keyword("align"));
        // A styled stack draws its surface; a disabled one takes no
        // input.
        let style = self
            .style_of(element)
            .map(|style| format!(", style = BernStyles.{}", style.name));
        let enabled = element
            .expr("enabled")
            .map(|enabled| format!(", enabled = {}", self.expr(enabled)));
        // To the window's edges, under the app bar and the system bars.
        // With a backdrop (a canvas without a size) and no width of its
        // own, a stack in a column fills across it, as a block does, and
        // keeps the height its other layers give.
        let across = ctx.scope == Scope::Column
            && element.prop("width").is_none()
            && element.children.iter().any(|node| {
                matches!(node, Node::Element(child) if child.kind == "Canvas"
                    && child.prop("width").is_none()
                    && child.prop("height").is_none())
            });
        let under_bars = match (element.keyword("under_bars") == Some("true"), across) {
            (true, _) => ".bernUnderBars()",
            (false, true) => ".fillMaxWidth()",
            (false, false) => "",
        };
        let flex = self.stack_flex(element, ctx);
        let under_bars = format!("{under_bars}{flex}");
        if style.is_some() || enabled.is_some() {
            out.open(format!(
                "BernStack(Modifier{}{}{under_bars}, {alignment}{}{}) {{",
                self.reflow(element),
                self.size_modifiers(element),
                style.unwrap_or_default(),
                enabled.unwrap_or_default()
            ));
        } else {
            out.open(format!(
                "Box(Modifier{}{}{under_bars}, contentAlignment = {alignment}) {{",
                self.reflow(element),
                self.size_modifiers(element)
            ));
        }
        let backdrop = |node: &Node| match node {
            Node::Element(child) => {
                child.kind == "Rail"
                    || (child.kind == "Canvas"
                        && child.prop("width").is_none()
                        && child.prop("height").is_none())
            }
            _ => false,
        };
        let layers = Ctx {
            layer: true,
            layer_align: alignment,
            sized_layers: element.children.iter().any(|node| !backdrop(node)),
            scroll_content: ctx.scroll_content && element.prop("height").is_none(),
            ..ctx.within(Scope::Other)
        };
        // Inside, the bars are behind: a layer in it reaches no further.
        let under = element.keyword("under_bars") == Some("true");
        if under {
            out.open(
                "CompositionLocalProvider(LocalBernBarsPadding provides androidx.compose.foundation.layout.PaddingValues()) {",
            );
        }
        render_children(out, element, &layers);
        if under {
            out.close("}");
        }
        out.close("}");
    }

    pub(super) fn scale_box(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        out.open(format!(
            "BernScaleBox({}, {}) {{",
            self.length(element, "width")
                .unwrap_or_else(|| "0.dp".into()),
            self.length(element, "height")
                .unwrap_or_else(|| "0.dp".into())
        ));
        self.nodes(out, &element.children, &ctx.within(Scope::Other));
        out.close("}");
    }

    pub(super) fn positioned(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let length = |name| self.length(element, name).unwrap_or_else(|| "0.dp".into());
        // A layer that bleeds learns where it is going before any motion,
        // to know which edges of its scene it reaches.
        let bleed = element
            .expr("bleed")
            .map(|on| {
                let place = |name| match element.prop(name) {
                    Some(Prop::Number { value }) => format!("{}.dp", float(*value)),
                    Some(Prop::Expr { expr }) => format!("({}).toFloat().dp", self.expr(expr)),
                    _ => "0.dp".into(),
                };
                format!(
                    ", bleed = BernBleed({}, {}, {}, {}, {}, {})",
                    self.expr(on),
                    place("x"),
                    place("y"),
                    place("width"),
                    place("height"),
                    element
                        .keyword("animate")
                        .map(|token| crate::style::motion(self.app, token))
                        .unwrap_or_else(|| "null".into())
                )
            })
            .unwrap_or_default();
        out.open(format!(
            "BernPositioned({}, {}, {}, {}{bleed}) {{",
            length("x"),
            length("y"),
            length("width"),
            length("height")
        ));
        self.nodes(out, &element.children, &ctx.within(Scope::Other));
        out.close("}");
    }

    pub(super) fn marquee(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let value = |name, default: &str| {
            element
                .expr(name)
                .map(|e| self.expr(e))
                .unwrap_or_else(|| default.into())
        };
        let duration = match element.prop("duration") {
            Some(Prop::Number { value }) => double(*value),
            Some(Prop::Expr { expr }) => format!("({}).toDouble()", self.expr(expr)),
            _ => "8.0".into(),
        };
        let mut extra = String::new();
        if let Some(mode) = element.keyword("mode") {
            extra.push_str(&format!(", mode = {}", string(mode)));
        }
        if let Some(align) = element.keyword("align") {
            extra.push_str(&format!(", align = {}", string(align)));
        }
        if let Some(reset_key) = element.expr("reset_key") {
            extra.push_str(&format!(
                ", resetKey = ({}).toString()",
                self.expr(reset_key)
            ));
        }
        if ctx.scope == Scope::Row && element.keyword("mode") == Some("overflow") {
            extra.push_str(", modifier = Modifier.weight(1f)");
        }
        out.open(format!(
            "BernMarquee({duration}, {}, {}, ({}).toFloat(){extra}) {{",
            double(element.number("phase").unwrap_or(0.0)),
            value("paused", "false"),
            value("opacity", "1"),
        ));
        self.nodes(out, &element.children, &ctx.within(Scope::Other));
        out.close("}");
    }

    pub(super) fn accordion(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let modifier = if element.prop("height").is_none()
            && ctx.scope == Scope::Column
            && !ctx.scroll_content
        {
            ", modifier = Modifier.weight(1f)"
        } else {
            ""
        };
        let number = |name| match element.prop(name) {
            Some(Prop::Expr { expr }) => format!("({}).toInt()", self.expr(expr)),
            Some(Prop::Number { value }) => format!("{}", *value as i64),
            _ => "0".into(),
        };
        let motion = element
            .keyword("animate")
            .map(|token| crate::style::motion(self.app, token))
            .unwrap_or_else(|| "null".into());
        out.open(format!(
            "BernAccordion({}, {}, {}, {}, {}, {}, {motion}{modifier}) {{",
            number("count"),
            number("selected"),
            self.length(element, "collapsed_width")
                .unwrap_or_else(|| "86.dp".into()),
            self.length(element, "gap").unwrap_or_else(|| "8.dp".into()),
            self.length(element, "height")
                .unwrap_or_else(|| "null".into()),
            self.length(element, "corner")
                .unwrap_or_else(|| "0.dp".into()),
        ));
        self.nodes(out, &element.children, &ctx.within(Scope::Other));
        out.close("}");
    }

    pub(super) fn flow(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        out.open(format!(
            "BernFlow({}{}) {{",
            self.length(element, "gap").unwrap_or_else(|| "8.dp".into()),
            match element.keyword("align") {
                Some("center") => ", align = Alignment.CenterHorizontally",
                Some("trailing") => ", align = Alignment.End",
                _ => "",
            }
        ));
        self.children(out, element, &ctx.within(Scope::Flow));
        out.close("}");
    }

    pub(super) fn modal(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        // The modal's own transitions play on its card.
        let enter = match element.keyword("appear") {
            Some(name) => self.enter(Some(name), element.number("appear_delay")),
            None => "null".into(),
        };
        let exit = match element.keyword("disappear") {
            Some(name) => self.exit(Some(name)),
            None => "null".into(),
        };
        let dismiss = element
            .action
            .as_ref()
            .map(|a| format!(", dismiss = {{ {} }}", self.action(a)))
            .unwrap_or_default();
        out.open(format!(
            "BernModal({}, {}, {}, {enter}, {exit}{dismiss}) {{",
            self.length(element, "width")
                .unwrap_or_else(|| "960.dp".into()),
            // Without a height, as tall as its content.
            self.length(element, "height")
                .unwrap_or_else(|| "androidx.compose.ui.unit.Dp.Unspecified".into()),
            element.keyword("cover") == Some("compact"),
        ));
        self.nodes(out, &element.children, &ctx.within(Scope::Other));
        out.close("}");
    }

    /// `Shortcut`: its key runs the action while it is composed and
    /// enabled, without a control of its own.
    pub(super) fn key_shortcut(&self, out: &mut Out, element: &Element) {
        let enabled = self.enabled(element);
        let action = element
            .action
            .as_ref()
            .map(|a| self.action(a))
            .unwrap_or_else(|| "Unit".into());
        let quiet = if element.keyword("quiet") == Some("true") {
            ", quiet = true"
        } else {
            ""
        };
        let hold = self
            .field(element, "hold")
            .map(|field| {
                format!(
                    ", hold = {{ it: Boolean -> {field} = it }}, holdAfter = {}",
                    double(element.number("hold_after").unwrap_or(0.3))
                )
            })
            .unwrap_or_default();
        out.line(format!(
            "BernShortcut({}, {{ {enabled} }}{quiet}{hold}) {{ {action} }}",
            self.shortcut_keys(element, "key")
                .unwrap_or_else(|| string(""))
        ));
    }

    pub(super) fn timer(&self, out: &mut Out, element: &Element) {
        let enabled = self.enabled(element);
        let action = element
            .action
            .as_ref()
            .map(|a| self.action(a))
            .unwrap_or_else(|| "Unit".into());
        out.line(format!(
            "BernTimer({}, {enabled}) {{ {action} }}",
            double(element.number("interval").unwrap_or(1.0))
        ));
    }

    pub(super) fn watch(&self, out: &mut Out, element: &Element) {
        let value = element
            .expr("value")
            .map(|expr| self.expr(expr))
            .unwrap_or_else(|| "null".into());
        let action = element
            .action
            .as_ref()
            .map(|a| self.action(a))
            .unwrap_or_else(|| "Unit".into());
        out.line(format!("BernWatch({value}) {{ {action} }}"));
    }

    pub(super) fn control_group(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        out.open(format!(
            "BernControlGroup({}, {}) {{",
            self.text_prop(element, "label")
                .unwrap_or_else(|| "null".into()),
            self.length(element, "height")
                .unwrap_or_else(|| "null".into())
        ));
        self.nodes(out, &element.children, &ctx.within(Scope::Row));
        out.close("}");
    }

    pub(super) fn search_item(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let label = self.text_prop(element, "label").unwrap_or_default();
        let (action, file) = self.pressed(element);
        let target = self.target(element, ctx);
        let or_null = |name| {
            self.text_prop(element, name)
                .unwrap_or_else(|| "null".into())
        };
        let navigation = element
            .expr("navigation")
            .map(|e| self.expr(e))
            .unwrap_or_else(|| "true".into());
        // Choosing a result closes the palette first, also from an
        // external entry.
        let head = format!(
            "BernSearchItem({target}, {label}, {}, {}, {}, {navigation}, BernControlActions(activate = {{ {action} }}{file}))",
            Self::icon(element.icon("icon")),
            or_null("detail"),
            or_null("hint"),
        );
        if element.children.is_empty() {
            out.line(head);
        } else {
            out.open(format!("{head} {{"));
            self.nodes(out, &element.children, &ctx.within(Scope::Other));
            out.close("}");
        }
    }

    pub(super) fn rail(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let anchor = match element.keyword("anchor") {
            Some("start") => "BernRailAnchor.Start",
            Some("end") => "BernRailAnchor.End",
            _ => "BernRailAnchor.Center",
        };
        // A rail among the layers of a stack never makes the stack larger.
        // Holding only spans without a thickness of their own it is as
        // large as the stack; otherwise, beside layers that give the stack
        // its size, it takes the stack's length along its axis, its own
        // thickness across, and stands where the stack aligns its layers,
        // as a progress bar at the foot of a picture. A stack of rails
        // alone takes their size.
        let vertical = element.keyword("axis") == Some("vertical");
        let fills = Self::rail_fills(element);
        let aligned = ctx.layer && !fills && ctx.sized_layers;
        // In a row (a column, for a vertical rail) it takes the room the
        // others leave, after them, as a flexible view does.
        let modifier = if ctx.layer && fills {
            ", Modifier.matchParentSize()"
        } else if aligned && vertical {
            ", Modifier.fillMaxHeight()"
        } else if aligned {
            ", Modifier.fillMaxWidth()"
        } else if matches!(
            (ctx.scope, vertical),
            (Scope::Row, false) | (Scope::Column, true)
        ) {
            ", Modifier.weight(1f)"
        } else {
            ""
        };
        if aligned {
            out.open(format!(
                "Box(Modifier.matchParentSize(), contentAlignment = {}) {{",
                ctx.layer_align
            ));
        }
        let overhang = self
            .length(element, "overhang")
            .map(|overhang| format!(", overhang = {overhang}"))
            .unwrap_or_default();
        out.open(format!(
            "BernRail({}, {anchor}{modifier}{overhang}) {{",
            element.keyword("axis") == Some("vertical")
        ));
        let placed = Ctx {
            layer: false,
            ..ctx.within(Scope::Other)
        };
        self.nodes(out, &element.children, &placed);
        out.close("}");
        if aligned {
            out.close("}");
        }
    }

    /// The arguments of `BernPlace` for an element on a rail: its fraction
    /// `at`, or `from` and `to`, and the spring it moves with.
    pub(super) fn placement(&self, element: &Element) -> Option<String> {
        let fraction = |name: &str| match element.prop(name)? {
            Prop::Expr { expr } => Some(format!("({}).toDouble()", self.expr(expr))),
            Prop::Number { value } => Some(double(*value)),
            _ => None,
        };
        let (at, from, to) = (fraction("at"), fraction("from"), fraction("to"));
        if at.is_none() && from.is_none() && to.is_none() {
            return None;
        }
        let motion = element
            .keyword("animate")
            .map(|token| crate::style::motion(self.app, token))
            .unwrap_or_else(|| "null".into());
        let or_null = |value: Option<String>| value.unwrap_or_else(|| "null".into());
        Some(format!(
            "{}, {}, {}, {motion}",
            or_null(at),
            or_null(from),
            or_null(to)
        ))
    }

    /// Whether every element a rail places spans between two fractions
    /// without a size of its own across the rail, so that the rail has no
    /// thickness but what its parent gives it.
    pub(super) fn rail_fills(rail: &Element) -> bool {
        let across = if rail.keyword("axis") == Some("vertical") {
            "width"
        } else {
            "height"
        };
        let mut placed = Vec::new();
        Self::placed(&rail.children, &mut placed)
            && !placed.is_empty()
            && placed.iter().all(|element| {
                element.prop("from").is_some()
                    && element.prop("at").is_none()
                    && element.prop(across).is_none()
            })
    }

    /// The elements a rail places among `nodes`, through conditions and
    /// repetitions, which add no layout of their own; false when one is a
    /// component, whose size is not known here.
    fn placed<'n>(nodes: &'n [Node], found: &mut Vec<&'n Element>) -> bool {
        nodes.iter().all(|node| match node {
            Node::Element(element) if element.kind == "ForEach" => {
                Self::placed(&element.children, found)
            }
            Node::Element(element) => {
                found.push(element);
                true
            }
            Node::Component(_) => false,
            Node::If(node) => {
                node.branches
                    .iter()
                    .all(|(_, body)| Self::placed(body, found))
                    && Self::placed(&node.otherwise, found)
            }
            Node::IfLet(node) => {
                Self::placed(&node.then, found) && Self::placed(&node.otherwise, found)
            }
            Node::Match(node) => node.arms.iter().all(|arm| Self::placed(&arm.body, found)),
        })
    }

    pub(super) fn grid(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let gap = self.length(element, "gap").unwrap_or_else(|| "8.dp".into());
        let mut extra = String::new();
        if let Some(row_gap) = self.length(element, "row_gap") {
            extra.push_str(&format!(", rowGap = {row_gap}"));
        }
        // With `cell_ratio`, every row is as tall as the column
        // width gives.
        if let Some(ratio) = element.number("cell_ratio") {
            extra.push_str(&format!(
                ", cellRatio = {}, cellExtra = {}",
                float(ratio),
                self.length(element, "cell_extra")
                    .unwrap_or_else(|| "0.dp".into())
            ));
        }
        if element.keyword("masonry") == Some("true") {
            extra.push_str(", masonry = true");
        }
        let padding = self.padding(element);
        if !padding.is_empty() {
            extra.push_str(&format!(", modifier = Modifier{padding}"));
        }
        let min_width = self
            .length(element, "min_width")
            .unwrap_or_else(|| "120.dp".into());
        if let Some(each) = bern_ir::lazy_grid_items(element) {
            // A list lowered from a column keeps the column's gap (8 when it
            // gives none) and places its rows as the column would.
            let list = bern_ir::lowered_list_align(element).map(|align| match align {
                "center" => "Alignment.CenterHorizontally",
                "trailing" => "Alignment.End",
                _ => "Alignment.Start",
            });
            if let Some(align) = list {
                if element.prop("row_gap").is_none() {
                    extra.push_str(", rowGap = 8.dp");
                }
                extra.push_str(&format!(", align = {align}"));
            }
            let stagger = element.number("stagger");
            return self.lazy_grid(
                out,
                each,
                &min_width,
                &gap,
                &extra,
                list.is_some(),
                stagger,
                ctx,
            );
        }
        out.open(format!(
            "BernGrid(minWidth = {min_width}, gap = {gap}{extra}) {{"
        ));
        self.children(out, element, &ctx.within(Scope::Other));
        out.close("}");
    }

    /// A grid of one `ForEach`, which in a vertical scroll view composes
    /// only the rows near what is in sight (`BernLazyGrid`). A `list`
    /// lowered from a column takes no place in it while it has no rows.
    #[allow(clippy::too_many_arguments)]
    fn lazy_grid(
        &self,
        out: &mut Out,
        each: &Element,
        min_width: &str,
        gap: &str,
        extra: &str,
        list: bool,
        grid_stagger: Option<f64>,
        ctx: &Ctx,
    ) {
        let (Some(items), Some(template), Some(Prop::Key { name, .. })) =
            (each.expr("items"), &each.template, each.prop("key"))
        else {
            return;
        };
        let var = member(&template.var);
        let key = format!("{var}.{}", member(name));
        let mut inner = ctx.within(Scope::Other);
        inner.key = Some(key.clone());
        if list {
            out.open(format!("if (({}).isNotEmpty()) {{", self.expr(items)));
        }
        let stagger = each.number("stagger").or(grid_stagger);
        if let Some(step) = stagger {
            inner.stagger = true;
            out.open(format!(
                "BernStaggered(rememberBernStagger({})) {{",
                double(step)
            ));
        }
        out.open(format!(
            "BernLazyGrid({}, key = {{ {var} -> BernKey.of({key}) }}, minWidth = {min_width}, gap = {gap}{extra}) {{ {var} ->",
            self.expr(items)
        ));
        out.open(format!(
            "CompositionLocalProvider(LocalBernItemKeys provides LocalBernItemKeys.current + \"[${{{key}}}]\") {{"
        ));
        if ctx.scroll_items {
            inner.scroll_items = false;
            out.open(format!("Box(Modifier.bernScrollItem({key})) {{"));
            self.nodes(out, &each.children, &inner);
            out.close("}");
        } else {
            self.nodes(out, &each.children, &inner);
        }
        out.close("}");
        out.close("}");
        if stagger.is_some() {
            out.close("}");
        }
        if list {
            out.close("}");
        }
    }

    pub(super) fn form(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        if let Some(title) = self.text_prop(element, "title") {
            out.line(format!("BernChrome(title = {title})"));
        }
        // A form opening with a plain section starts at the top of its
        // page: the form sees that as it lays out, so it follows a heading
        // that a slot, a component or a condition gives.
        let or_null = |name| self.length(element, name).unwrap_or_else(|| "null".into());
        out.open(format!(
            "BernForm(gap = {}, rows = BernRows({}, {}, {})) {{",
            or_null("gap"),
            or_null("row_height"),
            or_null("padding_x"),
            or_null("padding_y"),
        ));
        // The form scrolls: its rows cannot share its height by weight.
        let rows = Ctx {
            scroll_content: true,
            ..ctx.within(Scope::Column)
        };
        self.nodes(out, &element.children, &rows);
        out.close("}");
    }

    pub(super) fn section(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let title = self
            .text_prop(element, "title")
            .unwrap_or_else(|| "null".into());
        let footer = self
            .text_prop(element, "footer")
            .unwrap_or_else(|| "null".into());
        let mut extra = String::new();
        if element.keyword("style") == Some("plain") {
            extra.push_str(", plain = true");
        }
        if let Some(x) = self.length(element, "padding_x") {
            extra.push_str(&format!(", paddingX = {x}"));
        }
        if let Some(y) = self.length(element, "padding_y") {
            extra.push_str(&format!(", paddingY = {y}"));
        }
        out.open(format!("BernSection({title}, {footer}{extra}) {{"));
        self.nodes(out, &element.children, &ctx.within(Scope::Other));
        out.close("}");
    }

    fn scroll_clip_modifier(&self, element: &Element) -> String {
        match element.expr("clip") {
            Some(expr) => match expr.kind {
                ExprKind::Literal {
                    value: Value::Bool(true),
                } => ".clipToBounds()".into(),
                ExprKind::Literal {
                    value: Value::Bool(false),
                } => String::new(),
                _ => format!(
                    ".then(if ({}) Modifier.clipToBounds() else Modifier)",
                    self.expr(expr)
                ),
            },
            None => String::new(),
        }
    }

    pub(super) fn tracked_scroll_view(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let horizontal = element.keyword("axis") == Some("horizontal");
        let snap = element
            .keyword("snap")
            .map(string)
            .unwrap_or_else(|| "null".into());
        let (position, on_position) =
            match (self.field(element, "position"), element.field("position")) {
                (Some(field), Some(field_ref)) => (
                    field.clone(),
                    format!("{{ {field} = it as {} }}", kotlin_type(&field_ref.ty)),
                ),
                _ => ("null".into(), "null".into()),
            };
        let arrival = if element.keyword("arrival").is_some() {
            crate::style::motion(self.app, "jelly")
        } else {
            "null".into()
        };
        // It takes the free room of the column or row it is in, as
        // a plain scroll view does.
        let flexible = match (ctx.scope, horizontal) {
            (Scope::Row, _) | (Scope::Column, false) => "Modifier.weight(1f)",
            (Scope::Column, true) => "Modifier",
            (Scope::Other | Scope::Flow, true) => "Modifier.bernFlexible(column = false)",
            (Scope::Other | Scope::Flow, false) => "Modifier.bernFlexible().fillMaxHeight()",
        };
        let mut extra = String::new();
        if let Some(anchor) = element.number("anchor") {
            extra.push_str(&format!(", anchor = {}", float(anchor)));
        }
        if let Some(field) = self.field(element, "browsing") {
            extra.push_str(&format!(", onBrowsing = {{ {field} = it }}"));
        }
        if let Some(field) = self.field(element, "page") {
            extra.push_str(&format!(", page = {field}"));
        }
        if let Some(expr) = element.expr("restore_key") {
            let key = if expr.ty == Type::Text {
                self.expr(expr)
            } else {
                format!("({}).toString()", self.expr(expr))
            };
            extra.push_str(&format!(", restoreKey = {key}"));
        }
        if let Some(expr) = element.expr("scroll_to") {
            extra.push_str(&format!(", scrollTo = {}", self.expr(expr)));
        }
        if let Some(expr) = element.expr("scroll_key") {
            extra.push_str(&format!(", scrollKey = {}", self.expr(expr)));
        }
        let clip = self.scroll_clip_modifier(element);
        out.open(format!(
            "BernScroll({horizontal}, {snap}, {position}, {on_position}, {}, {arrival}, 0.dp, {flexible}{clip}{extra}) {{",
            crate::style::motion(self.app, "smooth")
        ));
        // Its content lambda has no receiver: the column or row it
        // lays out in is passed down through `LocalBernFlex`.
        let inner = Ctx {
            scroll_items: true,
            ..ctx.within(Scope::Other)
        };
        self.nodes(out, &element.children, &inner);
        out.close("}");
    }

    pub(super) fn scroll_view(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let center = match element.prop("open_center") {
            Some(Prop::Number { value }) => Some(float(*value)),
            Some(Prop::Expr { expr }) => Some(format!("({}).toFloat()", self.expr(expr))),
            _ => None,
        };
        let restore_key = element.expr("restore_key").map(|expr| {
            if expr.ty == Type::Text {
                self.expr(expr)
            } else {
                format!("({}).toString()", self.expr(expr))
            }
        });
        let state = if let Some(key) = restore_key {
            let mut args = vec![key];
            if let Some(at) = element.number("open_at") {
                args.push(format!("openAt = {}", float(at)));
            }
            if let Some(at) = center {
                args.push(format!("openCenter = {at}"));
            }
            format!("rememberBernRestoredScroll({})", args.join(", "))
        } else {
            element
                .number("open_at")
                .map(|at| format!("rememberBernScroll({})", float(at)))
                .or_else(|| center.map(|at| format!("rememberBernCenterScroll({at})")))
                .unwrap_or_else(|| "rememberScrollState()".into())
        };
        let clip = self.scroll_clip_modifier(element);
        // A scroll view takes the free room of the column or row it
        // is in (a horizontal one only along a row), as on the
        // other targets.
        if element.keyword("axis") == Some("horizontal") {
            let flexible = match ctx.scope {
                Scope::Row => "Modifier.weight(1f)",
                Scope::Column => "Modifier",
                Scope::Other | Scope::Flow => "Modifier.bernFlexible(column = false)",
            };
            out.open(format!(
                "BernScrollRow({flexible}{clip}, {state}, gap = 8.dp) {{"
            ));
            self.nodes(out, &element.children, &ctx.within(Scope::Row));
        } else {
            // In a stack it takes the stack's height, as a scroll view
            // does in a layered stack on the other targets, so that a
            // short page does not shrink to its content.
            let flexible = match ctx.scope {
                Scope::Column | Scope::Row => "Modifier.weight(1f)",
                Scope::Other | Scope::Flow => "Modifier.bernFlexible().fillMaxHeight()",
            };
            // The part in sight reaches the grids in it, which compose
            // only the rows near it.
            out.open(format!(
                "BernScrollColumn({flexible}.fillMaxWidth(){clip}, {state}) {{",
            ));
            let content = Ctx {
                scroll_content: true,
                ..ctx.within(Scope::Column)
            };
            self.nodes(out, &element.children, &content);
        }
        out.close("}");
    }

    pub(super) fn preview_list(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        if let (Some(items), Some(template), Some(Prop::Key { name, .. })) = (
            element.expr("items"),
            &element.template,
            element.prop("key"),
        ) {
            let item = element.number("item_height").unwrap_or(1.0);
            let gap = element.number("gap").unwrap_or(0.0).max(0.0);
            let more = element.number("more_height").unwrap_or(22.0).max(0.0);
            let modifier = if ctx.scope == Scope::Column && !ctx.scroll_content {
                "Modifier.fillMaxWidth().weight(1f)"
            } else {
                "Modifier.fillMaxSize()"
            };
            let var = member(&template.var);
            out.open(format!("BoxWithConstraints({modifier}.clipToBounds()) {{"));
            out.line(format!("val previewItems = {}", self.expr(items)));
            out.line("val previewHeight = maxHeight.value");
            out.line(format!("val previewCount = if (!previewHeight.isFinite() || previewHeight <= 0f || {item} <= 0.0) 0 else if (previewItems.size * {item} + (previewItems.size - 1) * {gap} <= previewHeight) previewItems.size else ((previewHeight.toDouble() - {more}).coerceAtLeast(0.0) / {}).toInt().coerceIn(0, previewItems.size)", item + gap));
            out.open(format!("Column(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy({gap}.dp), horizontalAlignment = Alignment.CenterHorizontally) {{"));
            out.open(format!("for ({var} in previewItems.take(previewCount)) {{"));
            out.open(format!("key(BernKey.of({var}.{})) {{", member(name)));
            out.open(format!(
                "Box(Modifier.height({item}.dp), contentAlignment = Alignment.TopCenter) {{"
            ));
            self.nodes(out, &element.children, &ctx.within(Scope::Other));
            out.close("}");
            out.close("}");
            out.close("}");
            out.open(format!(
                "if (previewCount < previewItems.size && previewHeight >= {more}) {{"
            ));
            out.open(format!("Box(Modifier.height({more}.dp).background(bernSurfaceVariant(), RoundedCornerShape(50)).padding(horizontal = 6.dp), contentAlignment = Alignment.Center) {{"));
            out.line("Text(\"+${previewItems.size - previewCount}\", style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)");
            out.close("}");
            out.close("}");
            out.close("}");
            out.close("}");
        }
    }

    pub(super) fn list(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let lazy = element.kind == "List";
        // With `stagger`, the rows take turns appearing; without, rows of a
        // repetition are direct children of the container it stands in.
        let stagger = element.number("stagger");
        match (
            element.expr("items"),
            &element.template,
            element.prop("key"),
        ) {
            (Some(items), Some(template), Some(Prop::Key { name, .. })) => {
                let var = member(&template.var);
                let key = format!("{var}.{}", member(name));
                let mut inner = ctx.clone();
                inner.key = Some(key.clone());
                if stagger.is_some() {
                    inner.stagger = true;
                }
                // The clock reaches the rows of a lazy list too: they are
                // composed with the list's locals.
                if let Some(step) = stagger {
                    out.open(format!(
                        "BernStaggered(rememberBernStagger({})) {{",
                        double(step)
                    ));
                }
                if lazy {
                    if self.watch {
                        out.open("BernLazyList {");
                        out.open(format!(
                            "items({}, key = {{ {var} -> BernKey.of({key}) }}) {{ {var} ->",
                            self.expr(items)
                        ));
                    } else {
                        out.open("LazyColumn(Modifier.fillMaxSize()) {");
                        let content_type = self.list_content_type(element, &items.ty, &var);
                        out.open(format!(
                            "items({}, key = {{ {var} -> BernKey.of({key}) }}, contentType = {content_type}) {{ {var} ->",
                            self.expr(items)
                        ));
                    }
                    out.open(format!(
                        "CompositionLocalProvider(LocalBernItemKeys provides LocalBernItemKeys.current + \"[${{{key}}}]\") {{"
                    ));
                    out.open(if self.watch {
                        "Column(Modifier.fillMaxWidth().padding(horizontal = 10.dp, vertical = 6.dp)) {"
                    } else {
                        "Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp)) {"
                    });
                    self.nodes(out, &element.children, &inner.within(Scope::Column));
                    out.close("}");
                    out.close("}");
                    if !self.watch {
                        out.line("HorizontalDivider()");
                    }
                    out.close("}");
                    out.close("}");
                } else {
                    out.open(format!("for ({var} in {}) {{", self.expr(items)));
                    out.open(format!("key(BernKey.of({key})) {{"));
                    out.open(format!(
                        "CompositionLocalProvider(LocalBernItemKeys provides LocalBernItemKeys.current + \"[${{{key}}}]\") {{"
                    ));
                    if ctx.scroll_items {
                        inner.scroll_items = false;
                        out.open(format!("Box(Modifier.bernScrollItem({key})) {{"));
                        self.nodes(out, &element.children, &inner.within(Scope::Other));
                        out.close("}");
                    } else {
                        self.nodes(out, &element.children, &inner);
                    }
                    out.close("}");
                    out.close("}");
                    out.close("}");
                }
                if stagger.is_some() {
                    out.close("}");
                }
            }
            _ => {
                if lazy {
                    out.open(
                        "Column(Modifier.fillMaxWidth().bernVerticalScroll(rememberScrollState())) {",
                    );
                    let content = Ctx {
                        scroll_content: true,
                        ..ctx.within(Scope::Column)
                    };
                    self.children(out, element, &content);
                    out.close("}");
                } else {
                    self.children(out, element, ctx);
                }
            }
        }
    }

    /// Open the owner before any row/window/motion wrappers are emitted.
    pub(super) fn query_scope(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let binding = element.query("query").expect("typed query");
        let data = kotlin_type(&binding.result);
        let encode: Vec<_> = binding
            .args
            .iter()
            .map(|arg| encode(&arg.ty, &format!("({})", self.expr(arg)), "writer"))
            .collect();
        let params = format!(
            "run {{ val writer = BernWriter(); {}; writer.bytes() }}",
            encode.join("; ")
        );
        let count = match &binding.result {
            Type::List { .. } => format!("{{ data: {data} -> data.size }}"),
            Type::Optional { .. } => format!("{{ data: {data} -> if (data == null) 0 else 1 }}"),
            _ => "null".into(),
        };
        let presented = element
            .query_presentation()
            .map(|e| self.expr(e))
            .unwrap_or_else(|| "true".into());
        let modifier = ctx
            .query_modifier
            .map(|m| format!(", modifier = {m}"))
            .unwrap_or_default();
        out.open(format!(
            "BernQueryScope({}, {}, {params}, {presented}, {{ reader -> {} }}, {count}{modifier}) {{ __bernQuery ->",
            binding.query, self.target(element, ctx), decode(&binding.result, "reader")
        ));
    }

    pub(super) fn query(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let (Some(binding), Some(template)) = (element.query("query"), &element.template) else {
            return;
        };
        let data = kotlin_type(&binding.result);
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
        let shown = match &binding.result {
            Type::List { .. } if empty.is_some() => "if (data.isEmpty()) null else data",
            _ => "data",
        };
        let (header, body) = element.query_children();
        if let Some(header) = header {
            out.open("BernQueryStatusLayout(__bernQuery.phase.needsStatusHeader, header = {");
            self.nodes(out, header, &ctx.within(Scope::Column));
            out.close("}) {");
            out.indent += 1;
        }
        out.open("BernQueryView(__bernQuery,");
        out.line(format!(
            "{loading}, {}, {}, {failed},",
            empty.unwrap_or_else(|| "null".into()),
            string(icon)
        ));
        out.line(format!("{{ data: {data} -> {shown} }},"));
        if let Some(skeleton_nodes) = &element.skeleton {
            let wrapped = body.len() == 1
                && skeleton_nodes.len() == 1
                && !matches!(&body[0], Node::Element(el) if el.kind == "ForEach");
            let skel_ctx = if wrapped {
                Ctx {
                    scroll_content: ctx.scroll_content,
                    ..ctx.within(Scope::Other)
                }
            } else {
                ctx.clone()
            };
            let skel_flex = if wrapped {
                let fills_h = !ctx.scroll_content && self.fills_height(body, &mut HashSet::new());
                let fills_w = self.fills_width(body, &mut HashSet::new());
                let keeps_w = fills_w && self.spaced_width(body, &mut HashSet::new());
                match ctx.scope {
                    Scope::Column if fills_h => ".weight(1f)",
                    Scope::Row if fills_w && keeps_w && fills_h => {
                        ".weight(1f).bernRowKeeps().fillMaxHeight()"
                    }
                    Scope::Row if fills_w && keeps_w => ".weight(1f).bernRowKeeps()",
                    Scope::Row if fills_w && fills_h => ".weight(1f).fillMaxHeight()",
                    Scope::Row if fills_w => ".weight(1f)",
                    Scope::Row if fills_h => ".fillMaxHeight()",
                    Scope::Other | Scope::Flow if fills_h && fills_w && keeps_w => {
                        ".bernFlexible(keeps = true).fillMaxHeight()"
                    }
                    Scope::Other | Scope::Flow if fills_h && fills_w => {
                        ".bernFlexible().fillMaxHeight()"
                    }
                    Scope::Other | Scope::Flow if fills_h => {
                        ".bernFlexible(row = false).fillMaxHeight()"
                    }
                    _ => "",
                }
            } else {
                ""
            };
            out.open("skeleton = {");
            self.nodes(out, skeleton_nodes, &skel_ctx);
            out.close("},");
            out.line(format!("wrappedSkeleton = {wrapped},"));
            if !skel_flex.is_empty() {
                out.line(format!("skeletonModifier = Modifier{skel_flex},"));
            }
            out.close(format!(") {{ {} ->", member(&template.var)));
            out.indent += 1;
            self.nodes(out, body, &skel_ctx);
            out.close("}");
        } else {
            out.close(format!(") {{ {} ->", member(&template.var)));
            out.indent += 1;
            self.nodes(out, body, ctx);
            out.close("}");
        }
        if header.is_some() {
            out.close("}");
        }
    }

    pub(super) fn adaptive(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let target = if element.id.is_some() {
            self.target(element, ctx)
        } else {
            "null".into()
        };
        // The breakpoints are the application's, in `BernHost.layouts`; a
        // size without its own layout shows another one.
        out.open(format!("BernAdaptive({target},"));
        for size in LayoutSize::ALL {
            let layout = element.children.iter().find_map(|node| match node {
                Node::Element(layout) if layout.keyword("size") == Some(size.name()) => {
                    Some(layout)
                }
                _ => None,
            });
            match layout {
                Some(layout) => {
                    out.open(format!("{} = {{", size.name()));
                    self.nodes(out, &layout.children, &ctx.within(Scope::Other));
                    out.close("},");
                }
                None => out.line(format!("{} = null,", size.name())),
            }
        }
        // The layout a television or watch shows, chosen by the device.
        if let Some(layout) = element.children.iter().find_map(|node| match node {
            Node::Element(layout) if layout.keyword("size") == Some("tv") => Some(layout),
            _ => None,
        }) {
            out.open("tv = {");
            self.nodes(out, &layout.children, &ctx.within(Scope::Other));
            out.close("},");
        }
        if let Some(layout) = element.children.iter().find_map(|node| match node {
            Node::Element(layout) if layout.keyword("size") == Some("watch") => Some(layout),
            _ => None,
        }) {
            out.open("watch = {");
            self.nodes(out, &layout.children, &ctx.within(Scope::Other));
            out.close("},");
        }
        let flex = self.element_flex(element, ctx);
        if !flex.is_empty() {
            out.line(format!("modifier = Modifier{flex},"));
        }
        out.close(")");
    }

    /// Derive a stable `LazyColumn` `contentType` lambda for a `List` item
    /// template so Compose reuses matching slot subtrees in heterogeneous lists.
    fn list_content_type(&self, element: &Element, list_ty: &Type, var: &str) -> String {
        if let Some(Node::Match(choice)) = element
            .children
            .iter()
            .find(|node| matches!(node, Node::Match(_)))
        {
            return format!("{{ {var} -> ({}).bernName }}", self.expr(&choice.value));
        }
        if let Some(Node::If(branch)) = element
            .children
            .iter()
            .find(|node| matches!(node, Node::If(_)))
        {
            let mut expr = String::new();
            for (index, (cond, _)) in branch.branches.iter().enumerate() {
                expr.push_str(&format!("if ({}) {index} else ", self.expr(cond)));
            }
            expr.push_str(&branch.branches.len().to_string());
            return format!("{{ {var} -> {expr} }}");
        }
        if let Type::List { inner } = list_ty
            && matches!(inner.as_ref(), Type::Enum { .. })
        {
            return format!("{{ {var} -> {var}.bernName }}");
        }
        "{ _ -> \"bern_list_item\" }".into()
    }
}

/// Whether `nodes`, the children of a row or column, hold a `Spacer`,
/// directly or through conditions and repetitions.
fn has_direct_spacer(nodes: &[Node]) -> bool {
    nodes.iter().any(|node| match node {
        Node::Element(child) if child.kind == "Spacer" => true,
        Node::Element(child) if child.kind == "ForEach" => has_direct_spacer(&child.children),
        Node::If(branch) => {
            branch
                .branches
                .iter()
                .any(|(_, nodes)| has_direct_spacer(nodes))
                || has_direct_spacer(&branch.otherwise)
        }
        Node::IfLet(branch) => {
            has_direct_spacer(&branch.then) || has_direct_spacer(&branch.otherwise)
        }
        Node::Match(choice) => choice.arms.iter().any(|arm| has_direct_spacer(&arm.body)),
        _ => false,
    })
}

fn is_backdrop_layer(node: &Node) -> bool {
    matches!(node, Node::Element(child)
        if child.kind == "Rail"
            || (child.kind == "Canvas"
                && child.prop("width").is_none()
                && child.prop("height").is_none()))
}

fn stack_alignment(align: Option<&str>) -> &'static str {
    match align {
        Some("top_leading") => "Alignment.TopStart",
        Some("top") => "Alignment.TopCenter",
        Some("top_trailing") => "Alignment.TopEnd",
        Some("leading") => "Alignment.CenterStart",
        Some("trailing") => "Alignment.CenterEnd",
        Some("bottom_leading") => "Alignment.BottomStart",
        Some("bottom") => "Alignment.BottomCenter",
        Some("bottom_trailing") => "Alignment.BottomEnd",
        _ => "Alignment.Center",
    }
}

/// The box around an element written directly in a window, which starts
/// at the window's top leading corner: a column without a width spans the
/// window's width, its alignment placing its items across it, and a stack
/// without a size fills the window, its alignment placing its layers there.
pub(super) fn window_box(element: &Element) -> Option<String> {
    match element.kind.as_str() {
        "Column" if element.prop("width").is_none() => Some(format!(
            "Box(Modifier.fillMaxWidth(), contentAlignment = {}) {{",
            match element.keyword("align") {
                Some("center") => "Alignment.TopCenter",
                Some("trailing") => "Alignment.TopEnd",
                _ => "Alignment.TopStart",
            }
        )),
        // `under_bars` fills the window already.
        "Stack"
            if element.prop("width").is_none()
                && element.prop("height").is_none()
                && element.keyword("under_bars") != Some("true") =>
        {
            // The stack itself fills it, its surface too, not only the room
            // its layers are placed in.
            Some(format!(
                "Box(Modifier.fillMaxSize(), contentAlignment = {}, propagateMinConstraints = true) {{",
                stack_alignment(element.keyword("align"))
            ))
        }
        _ => None,
    }
}
