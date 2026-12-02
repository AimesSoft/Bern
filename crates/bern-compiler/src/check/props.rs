//! Props written as names, literals and resources, each checked for
//! the kind of prop it fills.

use super::{Checker, Scope, is_displayable, not_content};
use bern_ir as ir;
use bern_ir::spec::{self, PropKind};
use bern_protocol::Type;
use bern_syntax::{self as ast, Literal, UnaryOp};

fn const_number(expr: &ast::Expr) -> Option<f64> {
    match expr {
        ast::Expr::Literal {
            value: Literal::Int(value),
            ..
        } => Some(*value as f64),
        ast::Expr::Literal {
            value: Literal::Float(value),
            ..
        } => Some(*value),
        ast::Expr::Unary {
            op: UnaryOp::Neg,
            expr,
            ..
        } => const_number(expr).map(|value| -value),
        _ => None,
    }
}

impl Checker<'_> {
    pub(super) fn id(&mut self, expr: &ast::Expr, scoped_to_native: bool) -> Option<String> {
        let (value, span) = match expr {
            ast::Expr::Path(path) if path.single().is_some() => {
                (path.single().unwrap().to_string(), path.span())
            }
            ast::Expr::Literal {
                value: Literal::Text(text),
                span,
            } => (text.clone(), *span),
            other => {
                self.error(other.span(), "expected an identifier");
                return None;
            }
        };
        if value.is_empty()
            || !value
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            self.error(span, "ids use letters, digits, `_` and `-`");
        }
        if !scoped_to_native && !self.ids.insert(value.clone()) {
            self.error(
                span,
                format!("control id `{value}` is used twice in this component"),
            );
        }
        Some(value)
    }

    pub(super) fn native_file(&mut self, backend: &str, expr: &ast::Expr) -> Option<ir::Prop> {
        let ast::Expr::Literal {
            value: Literal::Text(path),
            span,
        } = expr
        else {
            self.error(
                expr.span(),
                format!("`{backend}` expects a string literal path relative to this `.rs` file"),
            );
            return None;
        };
        let exts = ir::native::backend_extensions(backend);
        if path.is_empty()
            || !exts
                .iter()
                .any(|ext| path.to_ascii_lowercase().ends_with(ext))
        {
            self.error(
                *span,
                format!(
                    "`{backend}` expects a relative path ending in {}",
                    exts.join(" or ")
                ),
            );
            return None;
        }
        Some(ir::Prop::NativeFile { path: path.clone() })
    }

    pub(super) fn native_name(&mut self, expr: &ast::Expr) -> Option<ir::Prop> {
        let (value, span) = match expr {
            ast::Expr::Path(path) if path.single().is_some() => {
                (path.single().unwrap().to_string(), path.span())
            }
            ast::Expr::Literal {
                value: Literal::Text(text),
                span,
            } => (text.clone(), *span),
            other => {
                self.error(other.span(), "expected an identifier for `name`");
                return None;
            }
        };
        let valid = !value.is_empty()
            && value.chars().next().is_some_and(|c| c.is_ascii_lowercase())
            && value
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
        if !valid {
            self.error(
                span,
                "`name` must be a lowercase snake_case identifier (e.g. `level` or `hover_at`)",
            );
            return None;
        }
        if crate::native::is_reserved_native_ident(&value) {
            self.error(
                span,
                format!("`{value}` is reserved across target languages; pick another name"),
            );
            return None;
        }
        Some(ir::Prop::Id { value })
    }

    pub(super) fn native_scalar(
        &mut self,
        prop_name: &str,
        expr: &ast::Expr,
        scope: &Scope,
    ) -> Option<ir::Prop> {
        match self.expr(expr, scope) {
            Some(lowered) if ir::native::is_native_scalar_type(&lowered.ty) => {
                Some(ir::Prop::Expr { expr: lowered })
            }
            Some(lowered) => {
                self.error(
                    expr.span(),
                    format!(
                        "`{prop_name}` accepts bool, i64, f64, String, an optional of i64/f64/String, or a Vec of bool/i64/f64/String, found {}",
                        lowered.ty.display()
                    ),
                );
                None
            }
            None => None,
        }
    }

    /// `feature: Contract::Feature`, naming a declared feature.
    pub(super) fn feature(&mut self, expr: &ast::Expr) -> Option<ir::Prop> {
        let ast::Expr::Variant(variant) = expr else {
            self.error(
                expr.span(),
                "expected a feature of the component's contract, e.g. `MediaFeature::Clip`",
            );
            return None;
        };
        let contract = variant.ty.to_string();
        let feature = variant.variant.to_string();
        let Some(features) = self.contracts.get(&contract) else {
            self.error(
                variant.ty.span(),
                format!("`{contract}` is not a `#[bern::features]` contract"),
            );
            return None;
        };
        if !features.contains(&feature) {
            self.error(
                variant.variant.span(),
                format!(
                    "contract `{contract}` has no feature `{feature}`; features: {}",
                    features.join(", ")
                ),
            );
            return None;
        }
        Some(ir::Prop::Feature { contract, feature })
    }

    pub(super) fn keyword(&mut self, expr: &ast::Expr, allowed: &[&str]) -> Option<ir::Prop> {
        match expr {
            ast::Expr::Path(path)
                if path
                    .single()
                    .is_some_and(|word| allowed.contains(&word.to_string().as_str())) =>
            {
                Some(ir::Prop::Keyword {
                    value: path.single().unwrap().to_string(),
                })
            }
            other => {
                self.error(
                    other.span(),
                    format!("expected one of: {}", allowed.join(", ")),
                );
                None
            }
        }
    }

    pub(super) fn icon(&mut self, expr: &ast::Expr) -> Option<ir::Prop> {
        match expr {
            ast::Expr::Literal {
                value: Literal::Text(name),
                span,
            } => {
                // The application's own icon: a declared `.svg` resource,
                // checked against `[resources]` with the other pictures.
                if name.to_ascii_lowercase().ends_with(".svg") {
                    if let Err(message) = bern_protocol::check_resource_name(name) {
                        self.error(*span, message);
                        return None;
                    }
                    return Some(ir::Prop::Icon { name: name.clone() });
                }
                if name.is_empty()
                    || !name
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.')
                {
                    self.error(
                        *span,
                        "icon names use the Bern icon set (SF Symbols naming), e.g. \"gearshape\", or name a declared .svg resource",
                    );
                    return None;
                }
                Some(ir::Prop::Icon { name: name.clone() })
            }
            other => {
                self.error(other.span(), "expected an icon name literal");
                None
            }
        }
    }

    /// `"animation.svg"`: the name of the `.svg` resource an `Svg` shows.
    pub(super) fn svg_resource(&mut self, expr: &ast::Expr) -> Option<ir::Prop> {
        let ast::Expr::Literal {
            value: Literal::Text(name),
            span,
        } = expr
        else {
            self.error(expr.span(), "expected a declared .svg resource");
            return None;
        };
        if let Err(message) = bern_protocol::check_resource_name(name) {
            self.error(*span, message);
            return None;
        }
        if !name.to_ascii_lowercase().ends_with(".svg") {
            self.error(*span, "expected a declared .svg resource");
            return None;
        }
        Some(ir::Prop::Resource { name: name.clone() })
    }

    /// `"images/cover.png"`: the name of a PNG or JPEG resource. Whether
    /// `[resources]` declares it is checked for the whole application,
    /// library components included, once the components are lowered.
    pub(super) fn image_resource(&mut self, expr: &ast::Expr) -> Option<ir::Prop> {
        let ast::Expr::Literal {
            value: Literal::Text(name),
            span,
        } = expr
        else {
            self.error(
                expr.span(),
                "expected the name of a declared resource, e.g. \"images/cover.png\"",
            );
            return None;
        };
        if let Err(message) = bern_protocol::check_resource_name(name) {
            self.error(*span, message);
            return None;
        }
        let extension = name
            .rsplit_once('.')
            .map(|(_, ext)| ext.to_ascii_lowercase());
        if !extension.is_some_and(|ext| spec::IMAGE_EXTENSIONS.contains(&ext.as_str())) {
            self.error(
                *span,
                format!("`{name}` is not a PNG or JPEG image (.png, .jpg or .jpeg)"),
            );
            return None;
        }
        Some(ir::Prop::Resource { name: name.clone() })
    }

    fn number(&mut self, expr: &ast::Expr) -> Option<f64> {
        match expr {
            ast::Expr::Literal {
                value: Literal::Int(value),
                ..
            } => Some(*value as f64),
            ast::Expr::Literal {
                value: Literal::Float(value),
                ..
            } => Some(*value),
            ast::Expr::Unary {
                op: UnaryOp::Neg,
                expr,
                ..
            } => self.number(expr).map(|value| -value),
            other => {
                self.error(other.span(), "expected a numeric literal");
                None
            }
        }
    }

    pub(super) fn key(&mut self, expr: &ast::Expr, item_ty: Option<&Type>) -> Option<ir::Prop> {
        let (Some(field), Some(item_ty)) = (
            match expr {
                ast::Expr::Path(path) => path.single().cloned(),
                _ => None,
            },
            item_ty,
        ) else {
            self.error(
                expr.span(),
                "expected the name of a row field, e.g. `key: id`",
            );
            return None;
        };
        let Type::Record { name } = item_ty else {
            return None;
        };
        let def = self.types.record_def(name)?;
        let Some(index) = def.field_index(&field.to_string()) else {
            self.error(field.span(), format!("`{name}` has no field `{field}`"));
            return None;
        };
        if !matches!(def.fields[index].ty, Type::Int | Type::Text) {
            self.error(
                field.span(),
                "list keys must be `i64` or `String` fields; positions are not identities",
            );
            return None;
        }
        Some(ir::Prop::Key {
            field: index,
            name: field.to_string(),
        })
    }

    pub(super) fn parent_key(
        &mut self,
        expr: &ast::Expr,
        item_ty: Option<&Type>,
    ) -> Option<ir::Prop> {
        let (Some(field), Some(item_ty)) = (
            match expr {
                ast::Expr::Path(path) => path.single().cloned(),
                _ => None,
            },
            item_ty,
        ) else {
            self.error(
                expr.span(),
                "expected the name of an optional parent key field, e.g. `parent: parent_id`",
            );
            return None;
        };
        let Type::Record { name } = item_ty else {
            return None;
        };
        let def = self.types.record_def(name)?;
        let Some(index) = def.field_index(&field.to_string()) else {
            self.error(field.span(), format!("`{name}` has no field `{field}`"));
            return None;
        };
        if !matches!(
            &def.fields[index].ty,
            Type::Optional { inner } if matches!(**inner, Type::Int | Type::Text)
        ) {
            self.error(
                field.span(),
                "`parent` must be an `Option<i64>` or `Option<String>` field matching the node `key`",
            );
            return None;
        }
        Some(ir::Prop::Key {
            field: index,
            name: field.to_string(),
        })
    }

    pub(super) fn label_field(
        &mut self,
        expr: &ast::Expr,
        item_ty: Option<&Type>,
    ) -> Option<ir::Prop> {
        let (Some(field), Some(item_ty)) = (
            match expr {
                ast::Expr::Path(path) => path.single().cloned(),
                _ => None,
            },
            item_ty,
        ) else {
            self.error(
                expr.span(),
                "expected the name of an item field, e.g. `item_label: name`",
            );
            return None;
        };
        let Type::Record { name } = item_ty else {
            return None;
        };
        let def = self.types.record_def(name)?;
        let field_name = field.to_string();
        let Some(index) = def.field_index(&field_name) else {
            self.error(field.span(), format!("`{name}` has no field `{field}`"));
            return None;
        };
        let field_def = &def.fields[index];
        if !is_displayable(&field_def.ty, self.types) {
            self.error(
                field.span(),
                format!(
                    "`item_label` must be text, a number or a labelled enum, found {}",
                    field_def.ty.display()
                ),
            );
            return None;
        }
        if field_def.ty == Type::Text && !field_def.content {
            self.error(field.span(), not_content(&format!("{name}.{field_name}")));
            return None;
        }
        Some(ir::Prop::Key {
            field: index,
            name: field_name,
        })
    }

    pub(super) fn window_id(
        &mut self,
        expr: &ast::Expr,
        element: &str,
        prop: &str,
    ) -> Option<ir::Prop> {
        let ast::Expr::Path(path) = expr else {
            self.error(expr.span(), "expected a window identifier");
            return None;
        };
        let Some(id) = path.single() else {
            self.error(expr.span(), "expected a window identifier");
            return None;
        };
        let id = id.to_string();
        if !(element == "Window" && prop == "id") && !self.window_ids.contains(&id) {
            self.error(
                expr.span(),
                format!("window `{id}` is not declared in the WindowSet"),
            );
            return None;
        }
        Some(ir::Prop::Window { id })
    }

    /// `true` or `false`.
    pub(super) fn flag(&mut self, expr: &ast::Expr) -> Option<ir::Prop> {
        match expr {
            ast::Expr::Literal {
                value: Literal::Bool(value),
                ..
            } => Some(ir::Prop::Keyword {
                value: value.to_string(),
            }),
            other => {
                self.error(other.span(), "expected `true` or `false`");
                None
            }
        }
    }

    /// A keyboard shortcut: a literal such as `"cmd+k"`, checked now, or a
    /// text the shortcut follows, such as `app.keys.open`.
    pub(super) fn shortcut(&mut self, expr: &ast::Expr, scope: &Scope) -> Option<ir::Prop> {
        match expr {
            ast::Expr::Literal {
                value: Literal::Text(text),
                span,
            } => match spec::parse_shortcut(text) {
                Ok(value) => Some(ir::Prop::Keyword { value }),
                Err(message) => {
                    self.error(*span, format!("shortcut \"{text}\": {message}"));
                    None
                }
            },
            ast::Expr::Literal { span, .. } => {
                self.error(
                    *span,
                    "a shortcut is a literal such as \"cmd+k\", or a text it follows such as `app.keys.open`",
                );
                None
            }
            other => self
                .expect(other, &Type::Text, scope, "a shortcut")
                .map(|expr| ir::Prop::Expr { expr }),
        }
    }

    /// The kinds of file a control takes, written as a literal such as
    /// `"video .srt"`.
    pub(super) fn file_kinds(&mut self, expr: &ast::Expr) -> Option<ir::Prop> {
        match expr {
            ast::Expr::Literal {
                value: Literal::Text(text),
                span,
            } => match spec::parse_file_kinds(text) {
                Ok(value) => Some(ir::Prop::Keyword { value }),
                Err(message) => {
                    self.error(*span, format!("files \"{text}\": {message}"));
                    None
                }
            },
            other => {
                self.error(
                    other.span(),
                    "the kinds of file are a literal such as \"video .srt\"",
                );
                None
            }
        }
    }

    /// A length that follows a numeric expression.
    pub(super) fn length(
        &mut self,
        prop_name: &str,
        expr: &ast::Expr,
        scope: &Scope,
    ) -> Option<ir::Prop> {
        match self.expr(expr, scope) {
            Some(lowered) if matches!(lowered.ty, Type::Int | Type::Float) => {
                Some(ir::Prop::Expr { expr: lowered })
            }
            Some(lowered) => {
                self.error(
                    expr.span(),
                    format!("`{prop_name}` is a length, found {}", lowered.ty.display()),
                );
                None
            }
            None => None,
        }
    }

    /// A numeric literal in the range its prop takes on `element`.
    pub(super) fn literal_number(
        &mut self,
        element: &str,
        prop_name: &str,
        expr: &ast::Expr,
    ) -> Option<ir::Prop> {
        self.number(expr).and_then(|value| {
            // Sizes of pictures and grid cells, and the total of a
            // progress, are lengths and amounts above zero.
            let positive = matches!(
                (element, prop_name),
                ("Image" | "Svg", "width" | "height")
                    | ("Avatar", "size")
                    | ("SplitPane", "min_first" | "min_second")
                    | ("Grid", "min_width" | "cell_ratio")
                    | ("Progress", "total")
            );
            let positive = positive
                || matches!(
                    (element, prop_name),
                    (_, "scroll_scale") | ("Swipe", "distance")
                );
            if positive && value <= 0.0 {
                self.error(expr.span(), format!("`{prop_name}` must be above zero"));
                return None;
            }
            if prop_name == "nudge_scale" && (!value.is_finite() || value <= 0.0) {
                self.error(
                    expr.span(),
                    "`nudge_scale` must be finite and greater than zero",
                );
                return None;
            }
            if prop_name == "spin_period" && (!value.is_finite() || value == 0.0) {
                self.error(
                    expr.span(),
                    "`spin_period` must be a finite number of seconds other than zero",
                );
                return None;
            }
            if matches!(prop_name, "glow" | "blur") && (!value.is_finite() || value <= 0.0) {
                self.error(
                    expr.span(),
                    format!("`{prop_name}` must be finite and greater than zero"),
                );
                return None;
            }
            if element == "ScrollView" && prop_name == "anchor" && !(0.0..=1.0).contains(&value) {
                self.error(
                    expr.span(),
                    "`anchor` is a fraction of the view, from 0 to 1",
                );
                return None;
            }
            if prop_name == "glow_opacity" && !(value > 0.0 && value <= 1.0) {
                self.error(expr.span(), "`glow_opacity` is an opacity above 0, up to 1");
                return None;
            }
            if prop_name == "appear_delay" && (!value.is_finite() || value < 0.0) {
                self.error(
                    expr.span(),
                    "`appear_delay` must be a finite, nonnegative number of seconds",
                );
                return None;
            }
            if element == "Window"
                && prop_name == "hover_leave_delay"
                && (!value.is_finite() || value < 0.0)
            {
                self.error(
                    expr.span(),
                    "`hover_leave_delay` must be a finite, nonnegative number of seconds",
                );
                return None;
            }
            if element == "Tooltip"
                && prop_name == "detail_delay"
                && (!value.is_finite() || value < 0.0)
            {
                self.error(
                    expr.span(),
                    "`detail_delay` must be a finite, nonnegative number of milliseconds",
                );
                return None;
            }
            if prop_name == "stagger" && !(0.0..=1.0).contains(&value) {
                self.error(
                    expr.span(),
                    "`stagger` is a delay from 0 to 1 second between children",
                );
                return None;
            }
            if prop_name == "scroll_opacity" && !(0.0..=1.0).contains(&value) {
                self.error(expr.span(), "`scroll_opacity` is an opacity from 0 to 1");
                return None;
            }
            if (prop_name == "scroll_origin_x"
                || prop_name == "scroll_origin_y"
                || prop_name == "open_at")
                && !(0.0..=1.0).contains(&value)
            {
                self.error(
                    expr.span(),
                    format!("`{prop_name}` is a fraction of the element from 0 to 1"),
                );
                return None;
            }
            if prop_name == "skeleton_count"
                && (!value.is_finite() || value.fract() != 0.0 || !(1.0..=30.0).contains(&value))
            {
                self.error(
                    expr.span(),
                    "`skeleton_count` must be a whole number from 1 to 30",
                );
                return None;
            }
            if element == "Skeleton" {
                if prop_name == "fraction" && !(value > 0.0 && value <= 1.0) {
                    self.error(
                        expr.span(),
                        "`fraction` must be greater than 0 and at most 1",
                    );
                    return None;
                }
                if prop_name == "opacity" && !(0.0..=1.0).contains(&value) {
                    self.error(expr.span(), "`opacity` must be from 0 to 1");
                    return None;
                }
                if prop_name == "aspect" && (!value.is_finite() || value <= 0.0) {
                    self.error(expr.span(), "`aspect` must be finite and greater than zero");
                    return None;
                }
            }
            if element == "NumberInput" {
                if prop_name == "step" && (!value.is_finite() || value <= 0.0) {
                    self.error(expr.span(), "`step` must be finite and greater than zero");
                    return None;
                }
                if prop_name == "precision"
                    && (!value.is_finite() || value.fract() != 0.0 || !(0.0..=6.0).contains(&value))
                {
                    self.error(
                        expr.span(),
                        "`precision` must be a whole number from 0 to 6",
                    );
                    return None;
                }
            }
            if element == "TimePicker" {
                if matches!(prop_name, "min" | "max")
                    && (!value.is_finite()
                        || value.fract() != 0.0
                        || !(0.0..=1439.0).contains(&value))
                {
                    self.error(
                        expr.span(),
                        format!("`{prop_name}` must be a whole minute from 0 to 1439"),
                    );
                    return None;
                }
                if prop_name == "step"
                    && (!value.is_finite()
                        || value.fract() != 0.0
                        || !(1.0..=60.0).contains(&value))
                {
                    self.error(
                        expr.span(),
                        "`step` must be a whole number of minutes from 1 to 60",
                    );
                    return None;
                }
            }
            Some(ir::Prop::Number { value })
        })
    }

    /// A numeric expression.
    pub(super) fn number_value(
        &mut self,
        prop_name: &str,
        expr: &ast::Expr,
        scope: &Scope,
    ) -> Option<ir::Prop> {
        if matches!(prop_name, "opacity" | "saturation")
            && let Some(value) = const_number(expr)
            && !(0.0..=1.0).contains(&value)
        {
            self.error(expr.span(), format!("`{prop_name}` must be from 0 to 1"));
            return None;
        }
        match self.expr(expr, scope) {
            Some(lowered) if matches!(lowered.ty, Type::Int | Type::Float) => {
                Some(ir::Prop::Expr { expr: lowered })
            }
            Some(lowered) => {
                self.error(
                    expr.span(),
                    format!(
                        "`{prop_name}` must be a number, found {}",
                        lowered.ty.display()
                    ),
                );
                None
            }
            None => None,
        }
    }

    /// A value of the `selection` an enclosing `Sidebar` or `Tabs` binds.
    pub(super) fn selection_value(
        &mut self,
        expr: &ast::Expr,
        selection: Option<Type>,
        scope: &Scope,
    ) -> Option<ir::Prop> {
        match selection {
            Some(selection) => self
                .expect(expr, &selection, scope, "this value")
                .map(|expr| ir::Prop::Expr { expr }),
            None => {
                self.error(
                    expr.span(),
                    "this value needs an enclosing `Sidebar` or `Tabs` selection",
                );
                None
            }
        }
    }

    /// A value of the `route` an enclosing `Navigation` binds.
    pub(super) fn route(
        &mut self,
        expr: &ast::Expr,
        route: Option<Type>,
        scope: &Scope,
    ) -> Option<ir::Prop> {
        match route {
            Some(route) => self
                .expect(expr, &route, scope, "the route")
                .map(|expr| ir::Prop::Expr { expr }),
            None => {
                self.error(expr.span(), "`NavLink` must be inside a `Navigation`");
                None
            }
        }
    }

    /// The name of a transition or motion token `style!` provides, or of
    /// a hero.
    pub(super) fn style_name(
        &mut self,
        kind: PropKind,
        prop_name: &str,
        expr: &ast::Expr,
    ) -> Option<ir::Prop> {
        match expr {
            ast::Expr::Path(path) if path.single().is_some() => {
                let value = path.single().unwrap().to_string();
                let known = match kind {
                    PropKind::Transition => self.transitions.contains(&value),
                    PropKind::MotionToken => self.tokens.contains(&value),
                    _ => true,
                };
                if known {
                    Some(ir::Prop::Keyword { value })
                } else {
                    let what = if kind == PropKind::Transition {
                        "transition; declare it under `transition { … }` in `style!`"
                    } else {
                        "motion token; declare it under `motion { … }` in `style!`"
                    };
                    self.error(expr.span(), format!("`{value}` is not a {what}"));
                    None
                }
            }
            other => {
                self.error(other.span(), format!("`{prop_name}` takes a name"));
                None
            }
        }
    }

    /// A semantic color role, such as `accent` or `fill.subtle`.
    /// The color a text is drawn in: the accent or a status color.
    pub(super) fn text_color(&mut self, expr: &ast::Expr) -> Option<ir::Prop> {
        const TEXT_COLORS: &[&str] =
            &["accent", "status.success", "status.warning", "status.error"];
        let prop = self.color_role(expr)?;
        match &prop {
            ir::Prop::Keyword { value } if TEXT_COLORS.contains(&value.as_str()) => Some(prop),
            _ => {
                self.error(
                    expr.span(),
                    format!("a text's `color` is one of {}", TEXT_COLORS.join(", ")),
                );
                None
            }
        }
    }

    pub(super) fn color_role(&mut self, expr: &ast::Expr) -> Option<ir::Prop> {
        match expr {
            ast::Expr::Path(path) => {
                let role = path.dotted();
                if bern_ir::style::COLOR_ROLES.contains(&role.as_str()) {
                    Some(ir::Prop::Keyword { value: role })
                } else {
                    self.error(
                        expr.span(),
                        format!(
                            "`{role}` is not a color role; use one of {}",
                            bern_ir::style::COLOR_ROLES.join(", ")
                        ),
                    );
                    None
                }
            }
            other => {
                self.error(
                    other.span(),
                    "a color is a role such as `accent` or `fill.subtle`",
                );
                None
            }
        }
    }

    /// The name of a pattern `style!` declares.
    pub(super) fn pattern_name(&mut self, expr: &ast::Expr) -> Option<ir::Prop> {
        match expr {
            ast::Expr::Path(path) if path.single().is_some() => {
                let value = path.single().unwrap().to_string();
                if self.patterns.contains(&value) {
                    Some(ir::Prop::Keyword { value })
                } else {
                    self.error(
                        expr.span(),
                        format!("`{value}` is not a pattern; declare it under `pattern {{ … }}` in `style!`"),
                    );
                    None
                }
            }
            other => {
                self.error(other.span(), "`name` takes a pattern's name");
                None
            }
        }
    }

    /// A list of numbers.
    pub(super) fn number_list(
        &mut self,
        prop_name: &str,
        expr: &ast::Expr,
        scope: &Scope,
    ) -> Option<ir::Prop> {
        match self.expr(expr, scope) {
            Some(lowered) if matches!(&lowered.ty, Type::List { inner } if matches!(**inner, Type::Int | Type::Float)) => {
                Some(ir::Prop::Expr { expr: lowered })
            }
            Some(lowered) => {
                self.error(
                    expr.span(),
                    format!(
                        "`{prop_name}` is a list of numbers, found {}",
                        lowered.ty.display()
                    ),
                );
                None
            }
            None => None,
        }
    }

    /// A value that identifies something: text, a number or an enum.
    pub(super) fn key_value(
        &mut self,
        prop_name: &str,
        expr: &ast::Expr,
        scope: &Scope,
    ) -> Option<ir::Prop> {
        match self.expr(expr, scope) {
            Some(lowered) if matches!(lowered.ty, Type::Int | Type::Text | Type::Enum { .. }) => {
                Some(ir::Prop::Expr { expr: lowered })
            }
            Some(lowered) => {
                self.error(
                    expr.span(),
                    format!(
                        "`{prop_name}` identifies with text, a number or an enum, found {}",
                        lowered.ty.display()
                    ),
                );
                None
            }
            None => None,
        }
    }

    /// A value an element follows: scalars, and optionals or lists of them.
    pub(super) fn watched(
        &mut self,
        prop_name: &str,
        expr: &ast::Expr,
        scope: &Scope,
    ) -> Option<ir::Prop> {
        fn plain(ty: &Type) -> bool {
            match ty {
                Type::Bool | Type::Int | Type::Float | Type::Text | Type::Enum { .. } => true,
                Type::Optional { inner } | Type::List { inner } => plain(inner),
                Type::Unit | Type::Record { .. } => false,
            }
        }
        match self.expr(expr, scope) {
            Some(lowered) if plain(&lowered.ty) => Some(ir::Prop::Expr { expr: lowered }),
            Some(lowered) => {
                self.error(
                    expr.span(),
                    format!(
                        "`{prop_name}` follows a bool, number, text or enum, or an optional or list of them, found {}",
                        lowered.ty.display()
                    ),
                );
                None
            }
            None => None,
        }
    }

    /// A variant `style!` declares for `element`.
    pub(super) fn style_variant(&mut self, element: &str, expr: &ast::Expr) -> Option<ir::Prop> {
        match expr {
            ast::Expr::Path(path) if path.single().is_some() => {
                let variant = path.single().unwrap().to_string();
                if self
                    .variants
                    .iter()
                    .any(|(component, declared)| *component == element && *declared == variant)
                {
                    Some(ir::Prop::Keyword { value: variant })
                } else {
                    self.error(
                        expr.span(),
                        format!("`style!` declares no variant `{element}.{variant}`"),
                    );
                    None
                }
            }
            other => {
                self.error(other.span(), "a variant is a name, e.g. `variant: hero`");
                None
            }
        }
    }

    /// The name of a type.
    pub(super) fn type_name(&mut self, expr: &ast::Expr) -> Option<ir::Prop> {
        match expr {
            ast::Expr::Path(path) if path.single().is_some() => Some(ir::Prop::TypeName {
                name: path.single().unwrap().to_string(),
            }),
            other => {
                self.error(other.span(), "expected a type name");
                None
            }
        }
    }
}
