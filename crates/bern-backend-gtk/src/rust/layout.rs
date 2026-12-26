//! Layout containers: forms and sections, stacks and grids, scrolling,
//! rails, lists, queries and adaptive layouts.

use super::{Generator, Out, float, some, string};
use bern_ir::{Element, Node, Prop};

impl Generator<'_> {
    pub(super) fn form(&self, out: &mut Out, element: &Element) {
        self.children(
            out,
            &format!(
                "b::Form(p, c, b::FormProps {{ title: {}, gap: {}, row_height: {}, padding_x: {}, padding_y: {} }}, ",
                some(self.text_prop(element, "title")),
                Self::number(element, "gap"),
                Self::number(element, "row_height"),
                Self::number(element, "padding_x"),
                Self::number(element, "padding_y"),
            ),
            &element.children,
            ");",
        );
    }

    pub(super) fn section(&self, out: &mut Out, element: &Element) {
        self.children(
            out,
            &format!(
                "b::Section(p, c, b::SectionProps {{ title: {}, footer: {}, plain: {}, padding_x: {}, padding_y: {} }}, ",
                some(self.text_prop(element, "title")),
                some(self.text_prop(element, "footer")),
                element.keyword("style") == Some("plain"),
                Self::number(element, "padding_x"),
                Self::number(element, "padding_y"),
            ),
            &element.children,
            ");",
        );
    }

    pub(super) fn column_or_row(&self, out: &mut Out, element: &Element) {
        if let Some(each) = bern_ir::lazy_row_items(element)
            && let (Some(items), Some(template), Some(Prop::Key { field, .. })) =
                (each.expr("items"), &each.template, each.prop("key"))
        {
            let props = format!(
                "b::LazyRowProps {{ gap: {}, padding: {}, width: {}, height: {}, align: {}, animate: {}, max_width: {} }}",
                some(self.num(element, "gap")),
                self.padding(element),
                some(self.num(element, "width")),
                some(self.num(element, "height")),
                Self::keyword(element, "align"),
                self.animate(element),
                some(self.num(element, "max_width")),
            );
            self.children(
                out,
                &format!(
                    "b::LazyRow(p, c, {props}, {}, {field}, {}, {}, ",
                    self.getter(items),
                    string(&template.var),
                    some(
                        each.number("stagger")
                            .or_else(|| element.number("stagger"))
                            .map(float)
                    ),
                ),
                &each.children,
                ");",
            );
            return;
        }
        self.container_children(
            out,
            &format!(
                "b::Stack(p, c, b::StackProps {{ axis: {}, gap: {}, padding: {}, width: {}, height: {}, align: {}, animate: {}, reflow: {}, max_width: {} }}, ",
                string(if element.kind == "Column" { "column" } else { "row" }),
                some(self.num(element, "gap")),
                self.padding(element),
                some(self.num(element, "width")),
                some(self.num(element, "height")),
                Self::keyword(element, "align"),
                self.animate(element),
                some(Self::reflow(element).map(|token| self.motion(token))),
                some(self.num(element, "max_width")),
            ),
            element,
            ");",
        );
    }

    pub(super) fn grid(&self, out: &mut Out, element: &Element) {
        // A list lowered from a column keeps the column's gap: GTK's 8
        // where the column gives none.
        let lowered = bern_ir::lowered_list_align(element);
        let row_gap = self
            .num(element, "row_gap")
            .or_else(|| lowered.map(|_| "b::Num::Fixed(8.0)".to_string()));
        let props = format!(
            "b::GridProps {{ min_width: {}, gap: {}, row_gap: {}, padding: {}, animate: {}, cells: {}, reflow: {} }}",
            some(self.num(element, "min_width")),
            some(self.num(element, "gap")),
            some(row_gap),
            self.padding(element),
            self.animate(element),
            some(element.number("cell_ratio").map(|ratio| format!(
                "({}, {})",
                float(ratio),
                self.num(element, "cell_extra").unwrap_or_else(|| "b::Num::Fixed(0.0)".into())
            ))),
            some(Self::reflow(element).map(|token| self.motion(token))),
        );
        // A grid of one `ForEach` builds, in a vertical scroll view, only
        // the rows near what is in sight.
        if let Some(each) = bern_ir::lazy_grid_items(element)
            && let (Some(items), Some(template), Some(Prop::Key { field, .. })) =
                (each.expr("items"), &each.template, each.prop("key"))
        {
            self.children(
                out,
                &format!(
                    "b::LazyGrid(p, c, {props}, {}, {field}, {}, {}, {}, ",
                    self.getter(items),
                    string(&template.var),
                    some(
                        each.number("stagger")
                            .or_else(|| element.number("stagger"))
                            .map(float)
                    ),
                    some(lowered.map(string)),
                ),
                &each.children,
                ");",
            );
            return;
        }
        self.container_children(out, &format!("b::Grid(p, c, {props}, "), element, ");");
    }

    pub(super) fn stack(&self, out: &mut Out, element: &Element) {
        let was_stack = self.in_stack.replace(true);
        let transparent_detail = self.in_detail_top_level.get()
            && element.skeleton.is_none()
            && element.number("stagger").is_none()
            && element.prop("appear").is_none()
            && element.prop("disappear").is_none()
            && element.prop("hero").is_none();
        let prefix = format!(
            "b::Layers(p, c, b::LayersProps {{ align: {}, width: {}, height: {}, animate: {}, style: {}, enabled: {}, reflow: {}, under_bars: {} }}, ",
            Self::keyword(element, "align"),
            some(self.num(element, "width")),
            some(self.num(element, "height")),
            self.animate(element),
            self.style("Stack", element),
            self.enabled(element),
            some(Self::reflow(element).map(|token| self.motion(token))),
            element.keyword("under_bars") == Some("true"),
        );
        if transparent_detail {
            out.open(format!("{prefix}b::build(|p, c| {{"));
            self.nodes(out, &element.children);
            out.close("}));");
        } else {
            self.container_children(out, &prefix, element, ");");
        }
        self.in_stack.set(was_stack);
    }

    pub(super) fn scale_box(&self, out: &mut Out, element: &Element) {
        self.container_children(
            out,
            &format!(
                "b::ScaleBox(p, c, b::ScaleBoxProps {{ width: {}, height: {} }}, ",
                some(self.num(element, "width")),
                some(self.num(element, "height")),
            ),
            element,
            ");",
        );
    }

    pub(super) fn positioned(&self, out: &mut Out, element: &Element) {
        self.container_children(
            out,
            &format!(
                "b::Positioned(p, c, b::PositionedProps {{ x: {}, y: {}, width: {}, height: {}, animate: {}, bleed: {} }}, ",
                some(self.num(element, "x")),
                some(self.num(element, "y")),
                some(self.num(element, "width")),
                some(self.num(element, "height")),
                self.animate(element),
                self.value(element, "bleed"),
            ),
            element,
            ");",
        );
    }

    pub(super) fn marquee(&self, out: &mut Out, element: &Element) {
        self.children(
            out,
            &format!(
                "b::Marquee(p, c, b::MarqueeProps {{ duration: {}, phase: {}, paused: {}, opacity: {}, mode: {}, align: {}, reset_key: {} }}, ",
                some(self.num(element, "duration")),
                float(element.number("phase").unwrap_or(0.0)),
                self.value(element, "paused"),
                some(self.num(element, "opacity")),
                Self::keyword(element, "mode"),
                Self::keyword(element, "align"),
                self.value(element, "reset_key"),
            ),
            &element.children,
            ");",
        );
    }

    pub(super) fn accordion(&self, out: &mut Out, element: &Element) {
        self.children(
            out,
            &format!(
                "b::Accordion(p, c, b::AccordionProps {{ count: {}, selected: {}, collapsed_width: {}, gap: {}, height: {}, corner: {}, animate: {} }}, ",
                some(self.num(element, "count")),
                some(self.num(element, "selected")),
                some(self.num(element, "collapsed_width")),
                some(self.num(element, "gap")),
                some(self.num(element, "height")),
                some(self.num(element, "corner")),
                self.animate(element),
            ),
            &element.children,
            ");",
        );
    }

    pub(super) fn flow(&self, out: &mut Out, element: &Element) {
        self.container_children(
            out,
            &format!(
                "b::Flow(p, c, b::FlowProps {{ gap: {}, align: {} }}, ",
                some(self.num(element, "gap")),
                match element.keyword("align") {
                    Some("center") => "0.5",
                    Some("trailing") => "1.0",
                    _ => "0.0",
                },
            ),
            element,
            ");",
        );
    }

    pub(super) fn modal(&self, out: &mut Out, element: &Element) {
        self.children(
            out,
            &format!(
                "b::Modal(p, c, b::ModalProps {{ width: {}, height: {}, cover: {}, decor: {}, dismiss: {} }}, ",
                some(self.num(element, "width")),
                some(self.num(element, "height")),
                element.keyword("cover") == Some("compact"),
                some(self.decoration(element)),
                self.action(element),
            ),
            &element.children,
            ");",
        );
    }

    /// `Shortcut`: its keys run the action while it is mounted and
    /// enabled.
    pub(super) fn key_shortcut(&self, out: &mut Out, element: &Element) {
        out.line(format!(
            "b::KeyShortcut(p, c, b::KeyShortcutProps {{ keys: {}, bound: {}, enabled: {}, quiet: {}, hold: {}, hold_after: {} }}, {});",
            string(element.keyword("key").unwrap_or_default()),
            some(self.bound_keys(element, "key")),
            self.enabled(element),
            element.keyword("quiet") == Some("true"),
            some(self.field(element, "hold")),
            Self::number(element, "hold_after"),
            self.action(element),
        ));
    }

    /// `ShortcutInput`: a button that takes the next key pressed as the
    /// shortcut, which the action keeps.
    pub(super) fn shortcut_input(&self, out: &mut Out, element: &Element) {
        out.line(format!(
            "b::ShortcutInput(p, c, b::ShortcutInputProps {{ id: {}, label: {}, model: {}, prompt: {}, empty: {}, enabled: {}, label_hidden: {} }});",
            self.id(element),
            some(self.text_prop(element, "label")),
            some(self.model(element, "current", false)),
            some(self.text_prop(element, "prompt")),
            some(self.text_prop(element, "empty")),
            self.enabled(element),
            element.keyword("label_hidden") == Some("true"),
        ));
    }

    pub(super) fn timer(&self, out: &mut Out, element: &Element) {
        out.line(format!(
            "b::Timer(p, c, b::TimerProps {{ interval: {}, enabled: {} }}, {});",
            float(element.number("interval").unwrap_or(1.0)),
            self.enabled(element),
            self.action(element),
        ));
    }

    pub(super) fn watch(&self, out: &mut Out, element: &Element) {
        out.line(format!(
            "b::Watch(p, c, b::WatchProps {{ value: {} }}, {});",
            self.value(element, "value"),
            self.action(element),
        ));
    }

    pub(super) fn control_group(&self, out: &mut Out, element: &Element) {
        self.children(
            out,
            &format!(
                "b::ControlGroup(p, c, b::ControlGroupProps {{ label: {}, height: {} }}, ",
                some(self.text_prop(element, "label")),
                some(self.num(element, "height")),
            ),
            &element.children,
            ");",
        );
    }

    pub(super) fn scroll_view(&self, out: &mut Out, element: &Element) {
        self.children(
            out,
            &format!(
                "b::ScrollView(p, c, b::ScrollProps {{ axis: {}, snap: {}, position: {}, arrival_nudge: {}, hide_indicators: {}, mouse_indicators: {}, nudge_motion: {}, smooth: {}, open_at: {}, open_center: {}, anchor: {}, browsing: {}, page: {}, cross_wheel: {}, drag_scroll: {}, restore_key: {}, scroll_to: {}, scroll_key: {}, clip: {} }}, ",
                Self::keyword(element, "axis"),
                Self::keyword(element, "snap"),
                some(self.field(element, "position")),
                element.keyword("arrival") == Some("nudge"),
                element.keyword("indicators") == Some("hidden"),
                element.keyword("indicators") == Some("mouse"),
                self.motion("jelly"),
                self.motion("smooth"),
                some(element.number("open_at").map(float)),
                some(self.num(element, "open_center")),
                some(element.number("anchor").map(float)),
                some(self.field(element, "browsing")),
                some(self.field(element, "page")),
                element.keyword("wheel") == Some("cross"),
                self.value(element, "drag_scroll"),
                some(element.expr("restore_key").map(|value| format!("b::str(|c| rt::key_text(&{}))", self.expr(value)))),
                self.value(element, "scroll_to"),
                self.value(element, "scroll_key"),
                self.value(element, "clip"),
            ),
            &element.children,
            ");",
        );
    }

    pub(super) fn rail(&self, out: &mut Out, element: &Element) {
        self.children(
            out,
            &format!(
                "b::Rail(p, c, b::RailProps {{ vertical: {}, anchor: {}, overhang: {} }}, ",
                element.keyword("axis") == Some("vertical"),
                Self::keyword(element, "anchor"),
                some(self.num(element, "overhang")),
            ),
            &element.children,
            ");",
        );
    }

    pub(super) fn preview_list(&self, out: &mut Out, element: &Element) {
        if let (Some(items), Some(template), Some(Prop::Key { field, .. })) = (
            element.expr("items"),
            &element.template,
            element.prop("key"),
        ) {
            self.children(
                out,
                &format!(
                    "b::PreviewList(p, c, {}, {field}, {}, b::PreviewListProps {{ item_height: {}f64, gap: {}f64, more_height: {}f64 }}, ",
                    self.getter(items),
                    string(&template.var),
                    element.number("item_height").unwrap_or(1.0),
                    element.number("gap").unwrap_or(0.0),
                    element.number("more_height").unwrap_or(22.0),
                ),
                &element.children,
                ");",
            );
        }
    }

    pub(super) fn for_each(&self, out: &mut Out, element: &Element) {
        match (
            element.expr("items"),
            &element.template,
            element.prop("key"),
        ) {
            (Some(items), Some(template), Some(Prop::Key { field, .. })) => self.children(
                out,
                &format!(
                    "b::Each(p, c, {}, {field}, {}, {}, ",
                    self.getter(items),
                    string(&template.var),
                    Self::number(element, "stagger"),
                ),
                &element.children,
                ");",
            ),
            _ => self.nodes(out, &element.children),
        }
    }

    pub(super) fn query(&self, out: &mut Out, element: &Element) {
        let (Some(binding), Some(template)) = (element.query("query"), &element.template) else {
            return;
        };
        let params: Vec<_> = binding.args.iter().map(|arg| self.getter(arg)).collect();
        let condition = element.query_presentation();
        let decoration = self.decoration(element);
        let placement = self.placement(element);
        let (header, body) = element.query_children();
        let has_skeleton = element.skeleton.is_some();
        if condition.is_some() || header.is_some() || has_skeleton {
            out.open("{");
        }
        if let Some(header) = header {
            self.children(out, "let status_header = ", header, ";");
        }
        if let Some(skeleton_nodes) = &element.skeleton {
            self.children(out, "let skeleton = ", skeleton_nodes, ";");
        }
        let open = if condition.is_some() {
            "let draw = b::own_query(c,"
        } else {
            "b::Query(p, c,"
        };
        self.children(
            out,
            &format!(
                "{open} b::QueryProps {{ id: {}, query: {}, params: vec![{}], loading: {}, failed: {}, empty: {}, icon: {}, var: {}, placed: {}, status_header: {}, skeleton: {} }}, ",
                some(element.id.as_ref().map(|_| self.id(element))),
                binding.query,
                params.join(", "),
                some(self.text_prop(element, "loading")),
                some(self.text_prop(element, "failed")),
                some(self.text_prop(element, "empty")),
                Self::icon(element, "icon"),
                string(&template.var),
                placement.is_some() || decoration.is_some(),
                if header.is_some() { "Some(status_header)" } else { "None" },
                if has_skeleton { "Some(skeleton)" } else { "None" },
            ),
            body,
            ");",
        );
        if let Some(condition) = condition {
            if let Some(decor) = decoration {
                out.line(format!(
                    "let draw = b::build(move |p, c| b::Decorate(p, c, {decor}, Rc::clone(&draw)));"
                ));
            }
            if let Some(place) = placement {
                out.line(format!(
                    "let draw = b::build(move |p, c| b::Place(p, c, {place}, Rc::clone(&draw)));"
                ));
            }
            out.line(format!(
                "b::present_when(p, c, {}, draw);",
                self.getter(condition)
            ));
        }
        if condition.is_some() || header.is_some() || has_skeleton {
            out.close("}");
        }
    }

    /// One builder per layout size; the runtime picks one by the width
    /// available to it and the breakpoints from `[layouts]`.
    pub(super) fn adaptive(&self, out: &mut Out, element: &Element) {
        let layout = |size: &str| {
            element.children.iter().find_map(|node| match node {
                Node::Element(layout) if layout.keyword("size") == Some(size) => Some(layout),
                _ => None,
            })
        };
        out.open(format!(
            "b::Adaptive(p, c, {}, [",
            some(element.id.as_ref().map(|_| self.id(element)))
        ));
        // A desktop is never a television: a `tv` layout is not built.
        for size in ["compact", "medium", "expanded", "large"] {
            match layout(size) {
                Some(layout) => self.children(out, "Some(", &layout.children, "),"),
                None => out.line("None,"),
            }
        }
        out.close("]);");
    }
}
