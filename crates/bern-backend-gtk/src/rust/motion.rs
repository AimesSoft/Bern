//! Motion: where an element sits on its `Rail`, the decoration its
//! motion props make, and springs.

use super::{Generator, constant, float, some, string};
use bern_ir::{Element, Node, Prop};

/// Elements whose motion props wrap what they build: everything shown in
/// a layout except what builds content later or nothing at all.
fn decorates(kind: &str) -> bool {
    !matches!(
        kind,
        "ForEach" | "List" | "Toolbar" | "Toast" | "Inspector" | "Query"
    )
}

impl Generator<'_> {
    /// A motion token's spring.
    pub(super) fn motion(&self, name: &str) -> String {
        constant("M", name)
    }

    /// `animate`'s spring, for the bound lengths of an element.
    pub(super) fn animate(&self, element: &Element) -> String {
        some(element.keyword("animate").map(|token| self.motion(token)))
    }

    /// The spring a column or row's children slide with: its own `reflow`,
    /// or that of a `ForEach` whose rows are its children.
    pub(super) fn reflow(element: &Element) -> Option<&str> {
        fn rows(nodes: &[Node]) -> Option<&str> {
            nodes.iter().find_map(|node| match node {
                Node::Element(child) if child.kind == "ForEach" => child.keyword("reflow"),
                Node::If(node) => node
                    .branches
                    .iter()
                    .find_map(|(_, body)| rows(body))
                    .or_else(|| rows(&node.otherwise)),
                Node::IfLet(node) => rows(&node.then).or_else(|| rows(&node.otherwise)),
                Node::Match(node) => node.arms.iter().find_map(|arm| rows(&arm.body)),
                _ => None,
            })
        }
        element
            .keyword("reflow")
            .or_else(|| rows(&element.children))
    }

    /// The decoration of an element's motion props, if it has any.
    pub(super) fn decoration(&self, element: &Element) -> Option<String> {
        if !decorates(&element.kind) {
            return None;
        }
        let mut entries = Vec::new();
        let transition = |name: &str| {
            element
                .keyword(name)
                .map(|transition| format!("&{}", constant("X", transition)))
        };
        if let Some(appear) = transition("appear") {
            entries.push(format!("appear: Some({appear})"));
        }
        if let Some(disappear) = transition("disappear") {
            entries.push(format!("disappear: Some({disappear})"));
        }
        if let Some(hero) = element.keyword("hero") {
            let key = match element.expr("hero_key") {
                Some(key) => format!(
                    "b::get(|c| V::Text(format!(\"{{}}-{{}}\", {}, rt::key_text(&{}))))",
                    string(hero),
                    self.expr(key)
                ),
                None => format!("b::get(|_| V::Text({}.into()))", string(hero)),
            };
            entries.push(format!("hero: Some(({key}, {}))", self.motion("hero")));
        }
        if element.keyword("reveal") == Some("hover") {
            entries.push("reveal: true".into());
        }
        if let Some(tint) = element.keyword("tint") {
            entries.push(format!("tint: Some({})", string(tint)));
        }
        if let Some(appearance) = element.keyword("appearance") {
            entries.push(format!("appearance: Some({})", string(appearance)));
        }
        if let Some(delay) = element.number("appear_delay") {
            entries.push(format!("appear_delay: Some({})", float(delay)));
        }
        if let Some(when) = element.expr("nudge") {
            entries.push(format!(
                "nudge: Some(({}, {}))",
                self.getter(when),
                self.motion(element.keyword("nudge_motion").unwrap_or("jelly"))
            ));
        }
        if let Some(key) = element.expr("nudge_key") {
            entries.push(format!(
                "nudge_key: Some(({}, {}))",
                self.getter(key),
                self.motion(element.keyword("nudge_motion").unwrap_or("jelly"))
            ));
        }
        if let Some(scale) = element.number("nudge_scale") {
            entries.push(format!("nudge_scale: Some({})", float(scale)));
        }
        if let Some(when) = element.expr("spin") {
            entries.push(format!(
                "spin: Some(({}, {}))",
                self.getter(when),
                float(element.number("spin_period").unwrap_or(1.0))
            ));
        }
        // Both stay inside the element's corner.
        let corner = element.number("corner").unwrap_or(0.0);
        if let Some(radius) = element.number("glow") {
            entries.push(format!(
                "glow: Some(({}, {}, {}))",
                float(radius),
                float(element.number("glow_opacity").unwrap_or(0.4)),
                float(corner)
            ));
        }
        // A radius that follows state springs with the element's `animate`,
        // unless baked statically into a low-resolution preblurred image.
        if !bern_target_api::svg::static_preblur(element)
            && let Some(radius) = self.num(element, "blur")
        {
            entries.push(format!(
                "blur: Some(({radius}, {}, {}))",
                float(corner),
                self.animate(element)
            ));
        }
        if !bern_ir::spec::has_own_opacity(&element.kind)
            && let Some(opacity) = self.num(element, "opacity")
        {
            entries.push(format!(
                "opacity: Some(({opacity}, {}))",
                self.animate(element)
            ));
        }
        if let Some(reduce) = element.expr("reduce_motion") {
            entries.push(format!("reduce_motion: Some({})", self.getter(reduce)));
        }
        if let Some(seconds) = element.number("idle_area") {
            entries.push(format!("idle_area: Some({})", float(seconds)));
        }
        if let Some(hidden) = element.expr("cursor_hidden") {
            entries.push(format!("cursor_hidden: Some({})", self.getter(hidden)));
        }
        if let Some(scale) = element.number("scroll_scale") {
            entries.push(format!("scroll_scale: Some({})", float(scale)));
        }
        if let Some(opacity) = element.number("scroll_opacity") {
            entries.push(format!("scroll_opacity: Some({})", float(opacity)));
        }
        let origin = (
            element.number("scroll_origin_x"),
            element.number("scroll_origin_y"),
        );
        if origin.0.is_some() || origin.1.is_some() {
            entries.push(format!(
                "scroll_origin: Some(({}, {}))",
                float(origin.0.unwrap_or(0.5)),
                float(origin.1.unwrap_or(0.5))
            ));
        }
        (!entries.is_empty()).then(|| {
            format!(
                "b::Decor {{ {}, ..Default::default() }}",
                entries.join(", ")
            )
        })
    }

    /// Where an element sits on its `Rail`, if it says.
    pub(super) fn placement(&self, element: &Element) -> Option<String> {
        let fraction = |name: &str| match element.prop(name)? {
            Prop::Expr { expr } => Some(format!("b::Num::Bound({})", self.getter(expr))),
            Prop::Number { value } => Some(format!("b::Num::Fixed({})", float(*value))),
            _ => None,
        };
        let (at, from, to) = (fraction("at"), fraction("from"), fraction("to"));
        (at.is_some() || from.is_some() || to.is_some()).then(|| {
            format!(
                "b::PlaceProps {{ at: {}, from: {}, to: {}, motion: {} }}",
                some(at),
                some(from),
                some(to),
                self.animate(element)
            )
        })
    }
}
