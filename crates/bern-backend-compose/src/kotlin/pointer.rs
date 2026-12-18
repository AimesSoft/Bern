//! Pointer events of elements: double taps, context menus and wheel turns.

use super::{Ctx, Generator, Out, Scope};
use crate::names::double;
use bern_ir::Element;

impl Generator<'_> {
    /// The Kotlin of the action of the pointer event `kind` an element
    /// declares.
    pub(super) fn event_action(&self, element: &Element, kind: &str) -> Option<String> {
        let action = element.pointer_event(kind)?.action.as_ref()?;
        Some(self.action(action))
    }

    /// The `(action, delay)` of the `Hover` event an element declares. A watch
    /// has no pointer hovering.
    pub(super) fn hover_event(&self, element: &Element) -> Option<(String, f64)> {
        if self.watch {
            return None;
        }
        let hover = element.pointer_event("Hover")?;
        let action = hover.action.as_ref()?;
        Some((self.action(action), hover.number("delay").unwrap_or(0.0)))
    }

    /// The boolean setter lambda for `Hover(hovered:)`. A watch has no pointer
    /// hovering.
    pub(super) fn hover_state(&self, element: &Element) -> Option<String> {
        if self.watch {
            return None;
        }
        let hover = element.pointer_event("Hover")?;
        let field = self.field(hover, "hovered")?;
        Some(format!("{{ hovered: Boolean -> {field} = hovered }}"))
    }

    /// `.bernHover(…)` for the `Hover` event an element declares.
    pub(super) fn hover_modifier(&self, element: &Element) -> String {
        let hover = self.hover_event(element);
        let state = self.hover_state(element);
        match (hover, state) {
            (Some((action, delay)), None) => {
                if delay > 0.0 {
                    format!(".bernHover({{ {action} }}, {})", double(delay))
                } else {
                    format!(".bernHover({{ {action} }})")
                }
            }
            (Some((action, delay)), Some(on_change)) => {
                if delay > 0.0 {
                    format!(
                        ".bernHover({{ {action} }}, {}, onHoveredChange = {on_change})",
                        double(delay)
                    )
                } else {
                    format!(".bernHover({{ {action} }}, onHoveredChange = {on_change})")
                }
            }
            (None, Some(on_change)) => format!(".bernHover(null, onHoveredChange = {on_change})"),
            (None, None) => String::new(),
        }
    }

    /// `.bernWheel(…)` for the wheel events an element declares. A watch
    /// has no wheel; its crown scrolls instead.
    pub(super) fn wheel_modifier(&self, element: &Element) -> String {
        let up = self.event_action(element, "WheelUp");
        let down = self.event_action(element, "WheelDown");
        if self.watch || (up.is_none() && down.is_none()) {
            return String::new();
        }
        let lambda =
            |action: Option<String>| action.map_or_else(|| "null".into(), |a| format!("{{ {a} }}"));
        format!(".bernWheel({}, {})", lambda(up), lambda(down))
    }

    /// An element other than a button with pointer events, inside
    /// `BernPointerEvents`, which adds no layout: it takes the element's
    /// share of the row or column, and the element its constraints. The
    /// events are not content, so the element is realized without them.
    pub(super) fn with_pointer_events(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let content = Element {
            children: element.content().cloned().collect(),
            ..element.clone()
        };
        let mut args = vec![format!("Modifier{}", self.element_flex(&content, ctx))];
        if let Some(action) = self.event_action(element, "DoubleTap") {
            args.push(format!("onDoubleTap = {{ {action} }}"));
        }
        if !self.watch {
            for (kind, name) in [("WheelUp", "onWheelUp"), ("WheelDown", "onWheelDown")] {
                if let Some(action) = self.event_action(element, kind) {
                    args.push(format!("{name} = {{ {action} }}"));
                }
            }
            if let Some((action, delay)) = self.hover_event(element) {
                args.push(format!("onHover = {{ {action} }}"));
                if delay > 0.0 {
                    args.push(format!("hoverDelay = {}", double(delay)));
                }
            }
            if let Some(on_change) = self.hover_state(element) {
                args.push(format!("onHoveredChange = {on_change}"));
            }
        }
        match element.context_menu() {
            Some(items) => {
                self.menu_controls(out, &items, ctx);
                out.open(format!(
                    "BernPointerEvents({}, menu = {{ dismiss ->",
                    args.join(", ")
                ));
                self.menu_items(out, &items);
                out.close("}) {");
                out.indent += 1;
            }
            None => out.open(format!("BernPointerEvents({}) {{", args.join(", "))),
        }
        // The box takes the element's share of the row or column, so
        // inside it the element is out of that scope: a weight there
        // has no receiver.
        self.element_view(out, &content, &ctx.within(Scope::Other));
        out.close("}");
    }
}
