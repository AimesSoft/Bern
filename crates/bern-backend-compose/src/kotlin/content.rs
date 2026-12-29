//! What elements show: text, labels, pictures, video, progress and
//! toasts.

use super::{Ctx, Generator, Out};
use crate::names::{double, float, string};
use bern_ir::{Element, Prop};
use bern_protocol::Type;

impl Generator<'_> {
    /// The text style of a `Text` or `Label`: its style's, with the
    /// weight and size `style!` gives it, and its own `font_size` and
    /// `line_height`.
    fn text_style(&self, element: &Element) -> String {
        let style = string(element.keyword("style").unwrap_or("body"));
        let sp = |name: &str| match element.prop(name)? {
            Prop::Number { value } => Some(float(*value)),
            Prop::Expr { expr } => Some(format!("({}).toFloat()", self.expr(expr))),
            _ => None,
        };
        let mut args = vec![style];
        if let Some(size) = sp("font_size") {
            args.push(format!("size = {size}"));
        }
        if let Some(height) = sp("line_height") {
            args.push(format!("lineHeight = {height}"));
        }
        if let Some(font_family) = element.expr("font_family") {
            args.push(format!("fontFamily = {}", self.expr(font_family)));
        }
        if let Some(align) = element.keyword("align") {
            let value = match align {
                "center" => "TextAlign.Center",
                "trailing" => "TextAlign.End",
                _ => "TextAlign.Start",
            };
            args.push(format!("textAlign = {value}"));
        }
        let style = format!("bernTextStyle({})", args.join(", "));
        match element.expr("bold") {
            Some(bold) => format!("{style}.bernBold({})", self.expr(bold)),
            None => style,
        }
    }

    pub(super) fn text_view(&self, out: &mut Out, element: &Element) {
        let content = self.text_prop(element, "content").unwrap_or_default();
        let color = match (element.keyword("color"), element.keyword("emphasis")) {
            (Some(role), _) => format!("bernPalette().role({})", string(role)),
            (None, Some("secondary")) => "MaterialTheme.colorScheme.onSurfaceVariant".into(),
            (None, Some("tertiary")) => {
                "MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.7f)".into()
            }
            (None, _) => "Color.Unspecified".into(),
        };
        let style = self.text_style(element);
        let lines = element
            .number("lines")
            .filter(|lines| *lines > 0.0)
            .map(|lines| format!(", lines = {}", lines.max(1.0) as i64))
            .unwrap_or_default();
        let number = |name: &str| match element.prop(name) {
            Some(Prop::Number { value }) => Some(format!("{value:?}")),
            Some(Prop::Expr { expr }) => Some(format!("({}).toDouble()", self.expr(expr))),
            _ => None,
        };
        let lit = number("lit").map_or_else(String::new, |lit| {
            let route = self
                .text_prop(element, "lit_path")
                .map_or_else(String::new, |path| {
                    format!(
                        ", litPath = {{ {path} }}, litClock = {{ {} }}, litSince = {{ {} }}",
                        number("lit_clock").unwrap_or_else(|| "0.0".into()),
                        number("lit_since").unwrap_or_else(|| "0.0".into()),
                    )
                });
            format!(", lit = {{ {lit} }}{route}")
        });
        let streaming = element
            .expr("streaming")
            .map(|streaming| format!(", streaming = {}", self.expr(streaming)))
            .unwrap_or_default();
        let selectable = element.keyword("selectable") == Some("true");
        if selectable {
            out.open("BernSelectable {");
        }
        if let Some(ruby) = element.expr("ruby").map(|value| self.expr(value)) {
            let mark = element.keyword("mark").map_or_else(String::new, |role| {
                format!(", mark = BernColor.Role({})", string(role))
            });
            let markdown = if element.keyword("markdown") == Some("true") {
                ", markdown = true"
            } else {
                ""
            };
            out.line(format!(
                "BernRubyText({content}, {style}, {color}, ruby = {ruby}{lines}{lit}{mark}{markdown}{streaming})"
            ));
            if selectable {
                out.close("}");
            }
            return;
        }
        match element.keyword("mark") {
            _ if element.keyword("markdown") == Some("true") => out.line(format!(
                "BernMarkdownText({content}, {style}, {color}{lines}{streaming})"
            )),
            Some(role) => out.line(format!(
                "BernMarkedText({content}, {style}, {color}, BernColor.Role({}){lines}{streaming})",
                string(role)
            )),
            None => out.line(format!(
                "BernText({content}, {style}, {color}{lines}{lit}{streaming})"
            )),
        }
        if selectable {
            out.close("}");
        }
    }

    pub(super) fn label_view(&self, out: &mut Out, element: &Element) {
        let title = self.text_prop(element, "title").unwrap_or_default();
        let size = element
            .number("font_size")
            .map(|size| format!(", fontSize = {}", float(size)))
            .unwrap_or_default();
        let icon_only = if element.keyword("display") == Some("icon") {
            ", iconOnly = true"
        } else {
            ""
        };
        let color = element
            .keyword("color")
            .map(|role| format!(", color = BernColor.Role({})", string(role)))
            .unwrap_or_default();
        out.line(format!(
            "BernLabel({title}, {}, {}{size}{icon_only}{color})",
            Self::icon(element.icon("icon")),
            self.text_style(element)
        ));
    }

    pub(super) fn image(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let length = |name| self.length(element, name).unwrap_or_else(|| "null".into());
        let fit = match element.keyword("fit") {
            Some("cover") => "ContentScale.Crop",
            Some("fill") => "ContentScale.FillBounds",
            _ => "ContentScale.Fit",
        };
        // Rounded corners, the picture's alpha in the text color,
        // and a proportion of its own.
        let mut extra = String::new();
        if let Some(corner) = self.length(element, "corner") {
            extra.push_str(&format!(", corner = {corner}"));
        }
        if element.keyword("rendering") == Some("template") {
            extra.push_str(", template = true");
        }
        if let Some(aspect) = element.number("aspect") {
            extra.push_str(&format!(", aspect = {}", float(aspect)));
        }
        // Without a size it covers the room its container gives.
        if ["width", "height", "aspect"]
            .iter()
            .all(|name| element.prop(name).is_none())
        {
            extra.push_str(", covers = true");
        }
        if let Some(cap) = bern_target_api::svg::decode_max_side(self.app, element) {
            extra.push_str(&format!(", maxSide = {}.dp", float(cap)));
        }
        if bern_target_api::svg::static_preblur(element) {
            let blur = match element.prop("blur") {
                Some(Prop::Number { value }) => Some(float(*value)),
                Some(Prop::Expr { expr }) => {
                    Some(format!("({}).toFloat().coerceAtLeast(0f)", self.expr(expr)))
                }
                _ => None,
            };
            if let Some(blur) = blur {
                extra.push_str(&format!(", blur = {blur}"));
            }
        }
        if let Some(saturation) = element.expr("saturation") {
            let value = format!("({}).toFloat()", self.expr(saturation));
            let animated = match element.keyword("animate") {
                Some(token) => format!(
                    "bernFloat({value}, {})",
                    crate::style::motion(self.app, token)
                ),
                None => value,
            };
            extra.push_str(&format!(", saturation = {animated}"));
        }
        let placeholder = element.content().next();
        // A picture the engine gives, read at run time.
        let call = if let Some(source) = element.expr("source") {
            if bern_target_api::svg::one_size(element) {
                extra.push_str(", twice = true");
            }
            let url = if matches!(source.ty, Type::Optional { .. }) {
                format!("({})?.url", self.expr(source))
            } else {
                format!("({}).url", self.expr(source))
            };
            format!(
                "BernImageURL({url}, {}, {}, {}, {fit}{extra})",
                self.text_prop(element, "label")
                    .unwrap_or_else(|| "null".into()),
                length("width"),
                length("height"),
            )
        } else {
            // The picture where it is dark, and double-sampling at one size.
            if let Some(dark) = element.resource("dark_source") {
                extra.push_str(&format!(", dark = {}", string(dark)));
            }
            if bern_target_api::svg::one_size(element) {
                extra.push_str(", oneSize = true");
            }
            format!(
                "BernImage({}, {}, {}, {}, {fit}{extra})",
                string(element.resource("source").unwrap_or_default()),
                self.text_prop(element, "label")
                    .unwrap_or_else(|| "null".into()),
                length("width"),
                length("height"),
            )
        };
        if let Some(placeholder) = placeholder {
            out.open(format!("{call} {{"));
            self.node(out, placeholder, &ctx.within(super::Scope::Other));
            out.close("}");
        } else {
            out.line(call);
        }
    }

    pub(super) fn skeleton_view(&self, out: &mut Out, element: &Element) {
        let mut args = Vec::new();
        if let Some(width) = self.length(element, "width") {
            args.push(format!("width = {width}"));
        }
        if let Some(height) = self.length(element, "height") {
            args.push(format!("height = {height}"));
        }
        if let Some(fraction) = element.number("fraction") {
            args.push(format!("fraction = {}", float(fraction)));
        }
        if let Some(max_width) = self.length(element, "max_width") {
            args.push(format!("maxWidth = {max_width}"));
        }
        if let Some(aspect) = element.number("aspect") {
            args.push(format!("aspect = {}", float(aspect)));
        }
        if let Some(corner) = self.length(element, "corner") {
            args.push(format!("corner = {corner}"));
        }
        if let Some(shape) = element.keyword("shape") {
            args.push(format!("shape = {}", string(shape)));
        }
        let base_opacity = element.number("opacity").unwrap_or_else(|| {
            match element.keyword("tone").unwrap_or("media") {
                "primary" => 0.09,
                "secondary" => 0.06,
                _ => 0.07,
            }
        });
        args.push(format!("baseOpacity = {}", float(base_opacity)));
        if element.keyword("pulse") == Some("false") {
            args.push("pulse = false".into());
        }
        out.line(format!("BernSkeleton({})", args.join(", ")));
    }

    pub(super) fn web_page(&self, out: &mut Out, element: &Element) {
        let text = |name| {
            self.text_prop(element, name)
                .unwrap_or_else(|| "\"\"".into())
        };
        let close = element
            .action
            .as_ref()
            .map(|action| self.action(action))
            .unwrap_or_else(|| "Unit".into());
        out.line(format!(
            "BernWebPage({}, {}, {}, {}, {}, {}, {}) {{ {close} }}",
            text("url"),
            text("cookies_file"),
            text("cookie_domain"),
            text("user_agent"),
            text("close_on"),
            text("init_script"),
            self.text_prop(element, "label")
                .unwrap_or_else(|| "null".into()),
        ));
    }

    pub(super) fn svg(&self, out: &mut Out, element: &Element) {
        let value = |name, default: &str| {
            element
                .expr(name)
                .map(|e| self.expr(e))
                .unwrap_or_else(|| default.into())
        };
        out.line(format!(
            "BernSvg({}, {}, {}, {}, {}, {}, ({}).toDouble(), ({}).toDouble(), {}, {}, {})",
            string(element.resource("source").unwrap_or_default()),
            self.text_prop(element, "label")
                .unwrap_or_else(|| "null".into()),
            self.length(element, "width")
                .unwrap_or_else(|| "0.dp".into()),
            self.length(element, "height")
                .unwrap_or_else(|| "0.dp".into()),
            string(element.keyword("fit").unwrap_or("contain")),
            value("playing", "true"),
            value("speed", "1"),
            value("restart", "0"),
            element.keyword("interactive").unwrap_or("true"),
            self.text_prop(element, "data")
                .unwrap_or_else(|| "\"\"".into()),
            element.keyword("external_links").unwrap_or("false"),
        ));
    }

    pub(super) fn video(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let label = self
            .text_prop(element, "label")
            .unwrap_or_else(|| "null".into());
        let binding = match (element.expr("source"), element.prop("player")) {
            (Some(source), _) => {
                let value = self.expr(source);
                if matches!(source.ty, Type::Optional { .. }) {
                    format!("BernVideoBinding.Source(({value})?.url)")
                } else {
                    format!("BernVideoBinding.Source(({value}).url)")
                }
            }
            (None, Some(Prop::Player { id })) => {
                format!("BernVideoBinding.Player({})", string(id))
            }
            _ => "BernVideoBinding.Source(null)".into(),
        };
        let fit = match element.keyword("fit") {
            Some("cover") => "BernVideoFit.Cover",
            Some("fill") => "BernVideoFit.Fill",
            _ => "BernVideoFit.Contain",
        };
        out.line(format!(
            "BernVideo({}, {label}, {binding}, {}, {fit}{}{})",
            self.target(element, ctx),
            element.keyword("controls") != Some("none"),
            self.length(element, "corner")
                .map(|corner| format!(", corner = {corner}"))
                .unwrap_or_default(),
            if element.keyword("sizing") == Some("fill") {
                ", fillsContainer = true"
            } else {
                ""
            },
        ));
    }

    pub(super) fn progress(&self, out: &mut Out, element: &Element) {
        let label = self
            .text_prop(element, "label")
            .unwrap_or_else(|| "null".into());
        if element.keyword("style") == Some("ring")
            && let Some(value) = element.expr("value")
        {
            out.line(format!(
                "BernProgressRing(({}).toDouble(), {}, {}, {}, {label})",
                self.expr(value),
                double(element.number("total").unwrap_or(1.0)),
                self.length(element, "width")
                    .unwrap_or_else(|| "24.dp".into()),
                double(element.number("stroke_width").unwrap_or(3.0)),
            ));
            return;
        }
        let value = element
            .expr("value")
            .map(|value| format!("({}).toDouble()", self.expr(value)))
            .unwrap_or_else(|| "null".into());
        out.line(format!(
            "BernProgress({value}, {}, {label})",
            double(element.number("total").unwrap_or(1.0))
        ));
    }

    pub(super) fn toast(&self, out: &mut Out, element: &Element) {
        let content = self.text_prop(element, "content").unwrap_or_default();
        let key = element
            .expr("key")
            .map(|key| self.expr(key))
            .unwrap_or_else(|| content.clone());
        out.line(format!(
            "BernToast({content}, {}, {key}, {}, {})",
            Self::icon(element.icon("icon")),
            double(element.number("duration").unwrap_or(3.0)),
            crate::style::motion(self.app, "bouncy")
        ));
    }
}
