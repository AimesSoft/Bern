//! Bindings: paths into engine and session state, players and media
//! sources, and the session fields controls write to.

use super::{Checker, FieldExpect, Root, Scope, is_labeled_enum};
use bern_ir as ir;
use bern_protocol::{Type, Value};
use bern_syntax as ast;

impl Checker<'_> {
    pub(super) fn media_source(&mut self, expr: &ast::Expr, scope: &Scope) -> Option<ir::Prop> {
        let ast::Expr::Path(path) = expr else {
            self.error(
                expr.span(),
                "expected a `MediaSource` binding such as `app.clip`",
            );
            return None;
        };
        let lowered = self.binding(path, scope)?;
        let source = Type::Record {
            name: bern_media::MEDIA_SOURCE.into(),
        };
        if lowered.ty != source && lowered.ty != Type::optional(source) {
            self.error(
                path.span(),
                format!(
                    "`source` needs a MediaSource or Option<MediaSource>, found {}",
                    lowered.ty.display()
                ),
            );
            return None;
        }
        Some(ir::Prop::Expr { expr: lowered })
    }

    /// `players.preview` names an application player.
    pub(super) fn player_ref(&mut self, segments: &[syn::Ident], scope: &Scope) -> Option<String> {
        let root = segments.first()?;
        if !matches!(scope.get(&root.to_string()), Some(Root::Players)) || segments.len() != 2 {
            self.error(
                root.span(),
                "expected an application player such as `players.preview`",
            );
            return None;
        }
        let id = segments[1].to_string();
        if !self.player_ids.contains(&id) {
            self.error(
                segments[1].span(),
                format!("player `{id}` is not declared in the #[bern::players] catalog"),
            );
            return None;
        }
        Some(id)
    }

    pub(super) fn player(&mut self, expr: &ast::Expr, scope: &Scope) -> Option<ir::Prop> {
        let ast::Expr::Path(path) = expr else {
            self.error(
                expr.span(),
                "expected an application player such as `players.preview`",
            );
            return None;
        };
        self.player_ref(&path.segments, scope)
            .map(|id| ir::Prop::Player { id })
    }

    pub(super) fn field_prop(
        &mut self,
        expr: &ast::Expr,
        scope: &Scope,
        expect: FieldExpect,
    ) -> Option<ir::Prop> {
        self.session_field(expr, scope, expect)
            .map(|field| ir::Prop::Field { field })
    }

    pub(super) fn session_field(
        &mut self,
        expr: &ast::Expr,
        scope: &Scope,
        expect: FieldExpect,
    ) -> Option<ir::FieldRef> {
        let ast::Expr::Path(path) = expr else {
            self.error(expr.span(), "expected a session field such as `draft.name`");
            return None;
        };
        let root = path.segments[0].to_string();
        match scope.get(&root) {
            Some(Root::Session(session)) if path.segments.len() == 2 => {
                let session = session.clone();
                let def = self.sessions.iter().find(|def| def.name == session)?;
                let field_name = path.segments[1].to_string();
                let Some(field) = def.field_index(&field_name) else {
                    self.error(
                        path.segments[1].span(),
                        format!("`{session}` has no field `{field_name}`"),
                    );
                    return None;
                };
                let ty = def.fields[field].ty.clone();
                let ok = match expect {
                    FieldExpect::Text => ty == Type::Text,
                    FieldExpect::Bool => ty == Type::Bool,
                    FieldExpect::Number => ty == Type::Float,
                    FieldExpect::Int => ty == Type::Int,
                    FieldExpect::OptionalNumber => ty == Type::optional(Type::Float),
                    FieldExpect::File => {
                        let source = Type::Record {
                            name: bern_media::MEDIA_SOURCE.into(),
                        };
                        ty == source
                            || ty == Type::optional(source.clone())
                            || ty == Type::list(source)
                    }
                    FieldExpect::SaveFile => {
                        let source = Type::Record {
                            name: bern_media::MEDIA_SOURCE.into(),
                        };
                        ty == source || ty == Type::optional(source) || ty == Type::Text
                    }
                    FieldExpect::Date => {
                        ty == Type::Record {
                            name: bern_protocol::format::CALENDAR_DATE.into(),
                        }
                    }
                    FieldExpect::Position => matches!(ty, Type::Int | Type::Text),
                    FieldExpect::Keys => {
                        matches!(&ty, Type::List { inner } if matches!(**inner, Type::Int | Type::Text))
                    }
                    FieldExpect::Picker => is_labeled_enum(&ty, self.types),
                    FieldExpect::Selection => matches!(ty, Type::Enum { .. }),
                    FieldExpect::Path => {
                        matches!(&ty, Type::List { inner } if matches!(**inner, Type::Enum { .. }))
                    }
                    FieldExpect::NativeDraft => ir::native::is_native_draft_type(&ty),
                };
                if !ok {
                    let wanted = match expect {
                        FieldExpect::Text => "a `String` field",
                        FieldExpect::Bool => "a `bool` field",
                        FieldExpect::Number => "an `f64` field",
                        FieldExpect::Int => "an `i64` field",
                        FieldExpect::OptionalNumber => "an `Option<f64>` field",
                        FieldExpect::File => {
                            "a `MediaSource`, `Option<MediaSource>` or `Vec<MediaSource>` field"
                        }
                        FieldExpect::SaveFile => {
                            "a `MediaSource`, `Option<MediaSource>` or `String` field"
                        }
                        FieldExpect::Date => "a `CalendarDate` field",
                        FieldExpect::Position => {
                            "an `i64` or `String` field, like the keys of the items"
                        }
                        FieldExpect::Picker => "an enum field whose variants all have labels",
                        FieldExpect::Selection => "an enum field",
                        FieldExpect::Path => "a `Vec` of a route enum",
                        FieldExpect::Keys => {
                            "a `Vec<String>` or `Vec<i64>` field, like the keys of the items"
                        }
                        FieldExpect::NativeDraft => {
                            "a `bool`, `i64`, `f64`, `String` or `Option<f64>` field"
                        }
                    };
                    self.error(
                        path.span(),
                        format!("expected {wanted}, found {}", ty.display()),
                    );
                    return None;
                }
                Some(ir::FieldRef { session, field, ty })
            }
            Some(Root::Client(_)) => {
                self.error(
                    path.span(),
                    "controls only write to session state; engine state changes through commands",
                );
                None
            }
            None => {
                self.error(path.span(), format!("unknown binding `{root}`"));
                None
            }
            _ => {
                self.error(path.span(), "expected a session field such as `draft.name`");
                None
            }
        }
    }

    fn record_path(&mut self, mut ty: Type, segments: &[syn::Ident]) -> Option<(Vec<usize>, Type)> {
        let mut path = Vec::new();
        for segment in segments {
            let Type::Record { name } = &ty else {
                self.error(
                    segment.span(),
                    format!("{} has no field `{segment}`", ty.display()),
                );
                return None;
            };
            let def = self.types.record_def(name)?;
            let Some(index) = def.field_index(&segment.to_string()) else {
                self.error(segment.span(), format!("`{name}` has no field `{segment}`"));
                return None;
            };
            path.push(index);
            ty = def.fields[index].ty.clone();
        }
        Some((path, ty))
    }

    pub(super) fn binding(&mut self, path: &ast::PathExpr, scope: &Scope) -> Option<ir::Expr> {
        let root_name = path.segments[0].to_string();
        // `window` names the hosting window's UI state unless a parameter
        // or variable takes the name.
        if root_name == "window" && scope.get(&root_name).is_none() {
            let field = path.segments.get(1).map(ToString::to_string);
            let sizes = ir::LayoutSize::ALL.map(ir::LayoutSize::name);
            let known = field.as_deref() == Some("fullscreen")
                || field.as_deref() == Some("idle")
                || field.as_deref() == Some("hovered")
                || field.as_deref() == Some("short")
                || field.as_deref() == Some("rail")
                || field.as_deref() == Some("unfolded")
                || field.as_deref() == Some("tabletop")
                || field.as_deref() == Some("fold")
                || field.as_deref() == Some("tv")
                || field.as_deref() == Some("watch")
                || field.as_deref() == Some("webview")
                || field.as_deref() == Some("menu_bar")
                || field.as_deref() == Some("keyboard")
                || field.as_deref() == Some("touch")
                || field.as_deref() == Some("low_ram")
                || field.as_deref() == Some("app_version")
                || field.as_deref() == Some("key")
                || field.as_deref().is_some_and(|name| sizes.contains(&name));
            if !known || path.segments.len() != 2 {
                self.error(
                    path.span(),
                    "the hosting window offers `window.fullscreen` (the actual full-screen state), `window.idle` (no input for `idle_after` seconds), `window.hovered` (the pointer is inside the window), `window.key` (the instance key of a `multi: true` window, empty for single-instance windows), its size: `window.compact`, `window.medium`, `window.expanded`, `window.large`, `window.short` (shorter than the compact breakpoint, as a phone on its side), `window.fold` (where a foldable's fold lies), `window.tv` (the window is on a television), `window.watch` (the window is on a watch), `window.webview` (the target supports WebView), `window.menu_bar` (the application's `MenuBar` shows in the system menu bar), `window.keyboard` (a hardware keyboard is attached), `window.touch` (a direct touch screen is available), `window.low_ram` (the host reports a low-RAM device), and `window.app_version` (`version` of `[app]` in Bern.toml)",
                );
                return None;
            }
            let field = field.unwrap_or_default();
            // Known when the app is built: no target has anything to read.
            if field == "app_version" {
                let Some(version) = self.app_version else {
                    self.error(
                        path.span(),
                        "`window.app_version` is the version of an application, and a library belongs to none; take it as a parameter",
                    );
                    return None;
                };
                return Some(ir::Expr {
                    kind: ir::ExprKind::Literal {
                        value: Value::Text(version.to_string()),
                    },
                    ty: Type::Text,
                });
            }
            if field == "short" && self.layouts.is_none() {
                self.error(
                    path.span(),
                    "error[B402]: `window.short` needs the breakpoints of `[layouts]` in Bern.toml, e.g. `compact_below = 600`",
                );
            }
            // A television is a television whatever the breakpoints.
            if field != "fullscreen"
                && field != "idle"
                && field != "hovered"
                && field != "short"
                && field != "rail"
                && field != "unfolded"
                && field != "tabletop"
                && field != "fold"
                && field != "tv"
                && field != "watch"
                && field != "webview"
                && field != "menu_bar"
                && field != "keyboard"
                && field != "touch"
                && field != "low_ram"
                && field != "key"
            {
                match self.layouts {
                    None => {
                        self.error(
                            path.span(),
                            format!("error[B402]: `window.{field}` needs the breakpoints of `[layouts]` in Bern.toml, e.g. `compact_below = 600`"),
                        );
                    }
                    Some(config) => {
                        let size = ir::LayoutSize::parse(&field).expect("size");
                        if !config.has(size) {
                            let breakpoint = if size == ir::LayoutSize::Medium {
                                "medium_below"
                            } else {
                                "expanded_below"
                            };
                            self.error(
                                path.span(),
                                format!("`window.{field}` needs `{breakpoint}` in `[layouts]` of Bern.toml; without it the window is never {field}"),
                            );
                        }
                    }
                }
            }
            let ty = if field == "fold" {
                Type::Float
            } else if field == "key" {
                Type::Text
            } else {
                Type::Bool
            };
            return Some(ir::Expr {
                kind: ir::ExprKind::Binding {
                    binding: ir::Binding::Window { field },
                },
                ty,
            });
        }
        let Some(root) = scope.get(&root_name).cloned() else {
            self.error(
                path.span(),
                format!(
                    "unknown binding `{root_name}`; bindings start at a component parameter or template variable"
                ),
            );
            return None;
        };
        let rest = &path.segments[1..];
        let (binding, ty) = match root {
            Root::Client(namespace) => {
                let Some(first) = rest.first() else {
                    self.error(
                        path.span(),
                        "the client is not a value; read a state field such as `app.field`",
                    );
                    return None;
                };
                if namespace == self.protocol.namespace {
                    if first == "modules" && !self.protocol.modules.is_empty() {
                        let Some(module_ident) = rest.get(1) else {
                            self.error(
                                first.span(),
                                "read an optional module switch such as `app.modules.downloads`",
                            );
                            return None;
                        };
                        if rest.len() > 2 {
                            self.error(rest[2].span(), "`bool` has no fields");
                            return None;
                        }
                        let qualified = format!("modules.{module_ident}");
                        let Some(field) = self.protocol.state_index(&qualified) else {
                            self.error(
                                module_ident.span(),
                                format!("`{module_ident}` is not an optional module"),
                            );
                            return None;
                        };
                        (
                            ir::Binding::Engine {
                                field,
                                path: Vec::new(),
                            },
                            Type::Bool,
                        )
                    } else {
                        let Some(field) = self.protocol.state_index(&first.to_string()) else {
                            self.error(
                                first.span(),
                                format!(
                                    "protocol `{}` has no state field `{first}`",
                                    self.protocol.namespace
                                ),
                            );
                            return None;
                        };
                        let (sub, ty) =
                            self.record_path(self.protocol.state[field].ty.clone(), &rest[1..])?;
                        (ir::Binding::Engine { field, path: sub }, ty)
                    }
                } else {
                    // Each module state field sits in the composed catalog as
                    // `namespace.field`, so updates travel per field.
                    let qualified = format!("{namespace}.{first}");
                    let Some(field) = self.protocol.state_index(&qualified) else {
                        self.error(
                            first.span(),
                            format!("protocol `{namespace}` has no state field `{first}`"),
                        );
                        return None;
                    };
                    let (sub, ty) =
                        self.record_path(self.protocol.state[field].ty.clone(), &rest[1..])?;
                    (ir::Binding::Engine { field, path: sub }, ty)
                }
            }
            Root::Windows => {
                self.error(path.span(), "window handles are only used in actions");
                return None;
            }
            Root::Players => {
                let id = self.player_ref(&path.segments[..path.segments.len().min(2)], scope)?;
                let field = rest.get(1).map(ToString::to_string);
                let ty = field.as_deref().and_then(ir::player_field_type);
                let (Some(field), Some(ty), 3) = (field, ty, path.segments.len()) else {
                    self.error(
                        path.span(),
                        format!(
                            "read a field of the player, such as `players.{id}.position`: {}",
                            ir::PLAYER_FIELDS.join(", ")
                        ),
                    );
                    return None;
                };
                (ir::Binding::Player { player: id, field }, ty)
            }
            Root::Session(session) => {
                let Some(first) = rest.first() else {
                    self.error(
                        path.span(),
                        "session state is not a value; read a field such as `draft.name`",
                    );
                    return None;
                };
                let def = self.sessions.iter().find(|def| def.name == session)?;
                let Some(field) = def.field_index(&first.to_string()) else {
                    self.error(first.span(), format!("`{session}` has no field `{first}`"));
                    return None;
                };
                let field_ty = def.fields[field].ty.clone();
                let (sub, ty) = self.record_path(field_ty, &rest[1..])?;
                (
                    ir::Binding::Session {
                        session,
                        field,
                        path: sub,
                    },
                    ty,
                )
            }
            Root::Local(root, _) => {
                let (sub, ty) = self.record_path(root.clone(), rest)?;
                (
                    ir::Binding::Local {
                        name: root_name,
                        path: sub,
                        root,
                    },
                    ty,
                )
            }
        };
        Some(ir::Expr {
            kind: ir::ExprKind::Binding { binding },
            ty,
        })
    }
}
