//! Pointer events on any visual element, a slider's hover position and
//! declarations reading player state. No native window.
use bern_ir::{
    Action, Binding, Element, Expr, ExprKind, FieldRef, IfNode, Node, Prop, SessionDef,
    SessionFieldDef, SessionOp, SourceLocation, Text,
};
use bern_protocol::{Type, Value};
use bern_target_api::Target;
use std::path::Path;

fn element(kind: &str, children: Vec<Node>) -> Element {
    Element {
        kind: kind.into(),
        id: Some(format!("pointer_{}", kind.to_lowercase())),
        path: format!("test.{kind}"),
        props: Default::default(),
        template: None,
        children,
        action: None,
        skeleton: None,
        source: SourceLocation {
            file: "pointer_events.rs".into(),
            line: 1,
            column: 1,
        },
    }
}

fn field(index: usize, ty: Type) -> FieldRef {
    FieldRef {
        session: "pointer".into(),
        field: index,
        ty,
    }
}

fn toggle(index: usize) -> Action {
    Action::Session {
        field: field(index, Type::Bool),
        op: SessionOp::Toggle,
    }
}

fn event(kind: &str, index: usize) -> Node {
    let mut node = element(kind, vec![]);
    node.action = Some(toggle(index));
    Node::Element(node)
}

/// A `ContextMenu` with one item, toggling `index`.
fn menu(index: usize) -> Node {
    let mut item = element("MenuItem", vec![]);
    item.id = Some("replay".into());
    item.action = Some(toggle(index));
    Node::Element(element("ContextMenu", vec![Node::Element(item)]))
}

/// All four pointer events, toggling fields 1 to 4.
fn events() -> Vec<Node> {
    vec![
        event("DoubleTap", 1),
        menu(2),
        event("WheelUp", 3),
        event("WheelDown", 4),
    ]
}

fn toggled(index: usize) -> String {
    format!(
        "[](Ctx const& c) {{ c.Write(Field{{0, {index}}}, R::Not(c.Peek(Field{{0, {index}}}))); }}"
    )
}

fn player(field: &str) -> Expr {
    Expr {
        ty: bern_ir::player_field_type(field).unwrap(),
        kind: ExprKind::Binding {
            binding: Binding::Player {
                player: "preview".into(),
                field: field.into(),
            },
        },
    }
}

fn generate(body: Node) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let config = bern_compiler::config::load(&root.join("examples/hello/Bern.toml")).unwrap();
    let mut app = bern_compiler::compile(&config).unwrap().app;
    assert!(app.sessions.is_empty(), "the session below is session 0");
    let mut fields: Vec<SessionFieldDef> = (0..5)
        .map(|i| SessionFieldDef {
            name: format!("field{i}"),
            ty: if i == 0 { Type::Float } else { Type::Bool },
            initial: if i == 0 {
                Value::Float(0.5)
            } else {
                Value::Bool(false)
            },
        })
        .collect();
    fields.push(SessionFieldDef {
        name: "hover".into(),
        ty: Type::optional(Type::Float),
        initial: Value::Optional(None),
    });
    app.sessions.push(SessionDef {
        name: "pointer".into(),
        fields,
    });
    app.windows.windows[0].content = body;
    app.windows.windows[0].sessions.push("pointer".into());
    bern_backend_winui3::Generator::new(&app).interface()
}

/// The lines from the first containing `start` up to the one containing
/// `end`, both included.
fn between<'a>(code: &'a str, start: &str, end: &str) -> &'a str {
    let from = code
        .find(start)
        .unwrap_or_else(|| panic!("no `{start}` in {code}"));
    let to = from
        + code[from..]
            .find(end)
            .unwrap_or_else(|| panic!("no `{end}` in {code}"));
    &code[from..to + end.len()]
}

fn assert_events_attach(code: &str, inner: &str) {
    let expected = format!(
        "B::PointerEvents(p, c, {{.doubleTap = {}, .menu = std::vector<std::optional<B::MenuItemDef>>{{B::MenuItemDef{{.id = \"replay\", .action = {}}}}}, .wheelUp = {}, .wheelDown = {}}}, [](Parent const& p, Ctx const& c) {{",
        toggled(1),
        toggled(2),
        toggled(3),
        toggled(4)
    );
    assert!(code.contains(&expected), "missing {expected}: {code}");
    // The element itself stands directly in the builder: no wrapper.
    let attached = between(code, "B::PointerEvents(p, c, ", inner);
    assert_eq!(attached.lines().count(), 2, "{attached}");
    assert!(!code.contains("unsupported"), "{code}");
    assert!(!code.contains(".own = true"), "{code}");
    assert!(!code.contains("B::MenuItem("), "{code}");
}

#[test]
fn a_video_takes_double_taps_menus_and_wheel_turns() {
    let mut video = element("Video", events());
    video.props.insert(
        "player".into(),
        Prop::Player {
            id: "preview".into(),
        },
    );
    let code = generate(Node::Element(video.clone()));
    assert_events_attach(&code, "B::Video(p, c, {");
    assert_eq!(code.matches("B::Video(p, c, {").count(), 1);
    // Its own props are those it has without events.
    video.children.clear();
    let plain = generate(Node::Element(video));
    let line = |code: &str| {
        code.lines()
            .find(|line| line.contains("B::Video(p, c, {"))
            .unwrap()
            .trim()
            .to_string()
    };
    assert_eq!(line(&code), line(&plain));
    assert!(!plain.contains("B::PointerEvents("));
}

#[test]
fn a_stack_takes_pointer_events_beside_its_content() {
    let mut text = element("Text", vec![]);
    text.props.insert(
        "content".into(),
        Prop::Text {
            text: Text::Dynamic {
                expr: Expr {
                    ty: Type::Text,
                    kind: ExprKind::Literal {
                        value: Value::Text("over".into()),
                    },
                },
            },
        },
    );
    let mut children = vec![Node::Element(text)];
    children.extend(events());
    let mut stack = element("Stack", children);
    stack.props.insert(
        "under_bars".into(),
        Prop::Keyword {
            value: "true".into(),
        },
    );
    let code = generate(Node::Element(stack.clone()));
    assert_events_attach(&code, "B::Layers(p, c, {");
    assert_eq!(code.matches("B::Text(p, c, {").count(), 1);
    // Events among the children do not change the stack: the same props,
    // and no menu item counts as a control under the bars.
    let mut plain = stack;
    plain.children.truncate(1);
    let plain = generate(Node::Element(plain));
    let layers = |code: &str| {
        code.lines()
            .find(|line| line.contains("B::Layers(p, c, {"))
            .unwrap()
            .trim()
            .to_string()
    };
    assert_eq!(layers(&code), layers(&plain));
    assert!(!layers(&code).contains(".covers"), "{code}");
}

#[test]
fn a_button_keeps_its_double_tap_and_menu_and_takes_the_wheel() {
    let mut button = element("Button", vec![event("WheelUp", 3)]);
    button.action = Some(toggle(1));
    let code = generate(Node::Element(button.clone()));
    assert!(
        code.contains(&format!(
            "B::PointerEvents(p, c, {{.wheelUp = {}}}, [](Parent const& p, Ctx const& c) {{",
            toggled(3)
        )),
        "{code}"
    );
    // A wheel is not content: still a plain button.
    assert!(code.contains("B::Button(p, c, {"), "{code}");
    assert!(!code.contains("B::ContentButton("), "{code}");
    assert!(!code.contains("unsupported"), "{code}");

    button.children = events();
    let code = generate(Node::Element(button));
    let attach = code
        .lines()
        .find(|line| line.contains("B::PointerEvents(p, c, "))
        .unwrap();
    assert!(!attach.contains(".doubleTap"), "{attach}");
    assert!(!attach.contains(".menu"), "{attach}");
    assert!(
        attach.contains(&format!(".wheelUp = {}", toggled(3))),
        "{attach}"
    );
    assert!(
        attach.contains(&format!(".wheelDown = {}", toggled(4))),
        "{attach}"
    );
    let button = code
        .lines()
        .find(|line| line.contains("B::Button(p, c, {"))
        .unwrap();
    assert!(
        button.contains(&format!(".doubleTap = {}", toggled(1))),
        "{button}"
    );
    assert!(
        button.contains(
            ".menu = std::vector<std::optional<B::MenuItemDef>>{B::MenuItemDef{.id = \"replay\""
        ),
        "{button}"
    );
}

#[test]
fn a_slider_reports_where_the_pointer_hovers() {
    let mut slider = element("Slider", vec![event("WheelUp", 3), event("WheelDown", 4)]);
    slider.props.insert(
        "value".into(),
        Prop::Field {
            field: field(0, Type::Float),
        },
    );
    slider.props.insert(
        "hover".into(),
        Prop::Field {
            field: field(5, Type::optional(Type::Float)),
        },
    );
    slider
        .props
        .insert("min".into(), Prop::Number { value: 0.0 });
    slider
        .props
        .insert("max".into(), Prop::Number { value: 1.0 });
    let code = generate(Node::Element(slider));
    let line = code
        .lines()
        .find(|line| line.contains("B::Slider(p, c, {"))
        .unwrap();
    assert!(line.contains(".field = Field{0, 0}"), "{line}");
    assert!(line.ends_with(".hover = Field{0, 5}});"), "{line}");
    // The native slider takes the wheel too.
    assert!(
        code.contains(&format!(
            "B::PointerEvents(p, c, {{.wheelUp = {}, .wheelDown = {}, .own = true}}, ",
            toggled(3),
            toggled(4)
        )),
        "{code}"
    );
    let runtime = include_str!("../templates/cpp/bern_ui_widgets.inl");
    let slider = runtime
        .split_once("inline void Slider(")
        .unwrap()
        .1
        .split_once("struct PickOption")
        .unwrap()
        .0;
    assert!(slider.contains("Value::Some(Value::Float(*at)) : Value::None()"));
    assert!(slider.contains("PointerCanceledEvent()"));
}

#[test]
fn declarations_read_the_player_state_this_front_end_received() {
    let mut text = element("Text", vec![]);
    text.props.insert(
        "content".into(),
        Prop::Text {
            text: Text::Dynamic {
                expr: player("position_ms"),
            },
        },
    );
    let mut progress = element("Progress", vec![]);
    progress.props.insert(
        "value".into(),
        Prop::Expr {
            expr: player("progress"),
        },
    );
    let body = Node::Element(element(
        "Column",
        vec![
            Node::If(IfNode {
                branches: vec![(player("playing"), vec![Node::Element(text)])],
                otherwise: vec![],
            }),
            Node::Element(progress),
        ],
    ));
    let code = generate(body);
    for expected in [
        "if (R::Truthy(c.Player(\"preview\", \"playing\"))) return 0;",
        "R::Plain(c.Player(\"preview\", \"position_ms\"))",
        "return c.Player(\"preview\", \"progress\");",
    ] {
        assert!(code.contains(expected), "missing {expected}: {code}");
    }
    let core = include_str!("../templates/cpp/bern_ui_core.inl");
    let read = core
        .split_once("inline Value Ctx::Player(")
        .unwrap()
        .1
        .split_once("\n}\n")
        .unwrap()
        .0;
    for field in bern_ir::PLAYER_FIELDS {
        assert!(read.contains(&format!("field == \"{field}\"")), "{field}");
    }
    // The state is the hub's, read reactively.
    assert!(read.contains("Media::State("));
}

#[test]
fn hover_with_delay_attaches_to_pointer_owners_and_nav_links() {
    let mut hover = element("Hover", vec![]);
    hover.action = Some(toggle(1));
    hover
        .props
        .insert("delay".into(), Prop::Number { value: 0.35 });
    let mut img = element("Image", vec![Node::Element(hover.clone())]);
    img.props.insert(
        "source".into(),
        Prop::Resource {
            name: "images/bern.png".into(),
        },
    );
    let mut link = element("NavLink", vec![Node::Element(hover.clone())]);
    link.props.insert(
        "route".into(),
        Prop::Expr {
            expr: Expr {
                ty: Type::Int,
                kind: ExprKind::Literal {
                    value: Value::Int(1),
                },
            },
        },
    );
    let mut btn = element("Button", vec![Node::Element(hover)]);
    btn.action = Some(toggle(2));

    let code = generate(Node::Element(element(
        "Column",
        vec![Node::Element(img), Node::Element(link), Node::Element(btn)],
    )));
    assert!(!code.contains("unsupported"), "{code}");
    assert_eq!(
        code.matches(&format!(".hover = {}, .hoverDelay = 0.35", toggled(1)))
            .count(),
        3,
        "{code}"
    );
    assert!(code.contains("B::NavLink("), "{code}");
    assert!(code.contains("B::Button("), "{code}");
    let runtime = include_str!("../templates/cpp/bern_ui_widgets.inl");
    assert!(runtime.contains("DispatcherQueueTimer"), "{runtime}");
    assert!(runtime.contains("IsRepeating(false)"), "{runtime}");
}

#[test]
fn hover_state_and_button_window_drag_generate_isolated_props() {
    let field = field(1, Type::Bool);
    let mut hover_only = element("Hover", vec![]);
    hover_only.props.insert(
        "hovered".into(),
        Prop::Field {
            field: field.clone(),
        },
    );
    let row = element("Row", vec![Node::Element(hover_only)]);

    let mut hover_combo = element("Hover", vec![]);
    hover_combo
        .props
        .insert("hovered".into(), Prop::Field { field });
    hover_combo
        .props
        .insert("delay".into(), Prop::Number { value: 0.4 });
    hover_combo.action = Some(toggle(1));
    let stack = element("Stack", vec![Node::Element(hover_combo)]);

    let mut drag_btn = element("Button", vec![event("DoubleTap", 2)]);
    drag_btn.id = Some("drag_surface".into());
    drag_btn.action = Some(toggle(1));
    drag_btn.props.insert(
        "window_drag".into(),
        Prop::Expr {
            expr: Expr {
                ty: Type::Bool,
                kind: ExprKind::Literal {
                    value: Value::Bool(true),
                },
            },
        },
    );

    let mut plain_btn = element("Button", vec![]);
    plain_btn.id = Some("plain_btn".into());
    plain_btn.action = Some(toggle(1));

    let code = generate(Node::Element(element(
        "Column",
        vec![
            Node::Element(row),
            Node::Element(stack),
            Node::Element(drag_btn),
            Node::Element(plain_btn),
        ],
    )));
    assert!(!code.contains("unsupported"), "{code}");
    assert_eq!(code.matches(".hoverState = ").count(), 2, "{code}");
    assert!(
        code.contains(&format!(
            ".hover = {}, .hoverDelay = 0.4, .hoverState = ",
            toggled(1)
        )),
        "{code}"
    );
    assert_eq!(code.matches(".windowDrag = ").count(), 1, "{code}");
    let plain_idx = code.find("\"plain_btn\"").unwrap();
    let plain_end = code[plain_idx..].find(");").unwrap() + plain_idx;
    assert!(
        !code[plain_idx..plain_end].contains(".windowDrag"),
        "{code}"
    );
    let runtime = include_str!("../templates/cpp/bern_ui_widgets.inl");
    assert!(runtime.contains("CanStartButtonWindowDrag"), "{runtime}");
    assert!(runtime.contains("ButtonWindowDragState"), "{runtime}");
    assert!(
        runtime.contains("WindowManager::BeginPointerWindowDrag(*win);"),
        "{runtime}"
    );
    assert!(
        runtime.contains("WindowManager::EndPointerWindowDrag(*win, btn);"),
        "{runtime}"
    );
    assert!(
        !runtime.contains("bgDragActive"),
        "ButtonWindowDragState must not share bgDragActive with WindowDragArea / WireBackgroundDrag"
    );
    assert!(
        !runtime
            .lines()
            .any(|line| !line.trim_start().starts_with("///") && line.contains("WM_NCLBUTTONDOWN")),
        "ButtonClicks must not post WM_NCLBUTTONDOWN(HTCAPTION) from XAML pointer handlers"
    );
    assert!(
        runtime.contains("std::optional<Field> hoverState;"),
        "{runtime}"
    );
    let features = include_str!("../templates/cpp/bern_ui_features.inl");
    assert!(
        features.contains("popover->silenced = true;"),
        "MakePopover immediate cleanup must silence the popover before Hide()"
    );
    assert!(
        features.contains("if (!pres->live || popover->silenced) return;"),
        "PopoverButton flyout callbacks must ignore events after immediate cleanup"
    );
    assert!(
        features.contains("pres->loadedToken = button.Loaded("),
        "PopoverButton deferred ShowAt must track and revoke its Loaded token"
    );
}

#[test]
fn button_and_icon_button_repeat_props_generate_and_stay_isolated() {
    let mut repeat_btn = element("Button", vec![]);
    repeat_btn.id = Some("repeat_btn".into());
    repeat_btn.action = Some(toggle(1));
    repeat_btn.props.insert(
        "repeat".into(),
        Prop::Expr {
            expr: Expr {
                ty: Type::Bool,
                kind: ExprKind::Literal {
                    value: Value::Bool(true),
                },
            },
        },
    );
    repeat_btn
        .props
        .insert("repeat_delay".into(), Prop::Number { value: 0.4 });
    repeat_btn
        .props
        .insert("repeat_interval".into(), Prop::Number { value: 0.08 });

    let mut content_text = element("Text", vec![]);
    content_text.props.insert(
        "content".into(),
        Prop::Text {
            text: Text::Dynamic {
                expr: Expr {
                    ty: Type::Text,
                    kind: ExprKind::Literal {
                        value: Value::Text("+".into()),
                    },
                },
            },
        },
    );
    let mut content_btn = element("Button", vec![Node::Element(content_text)]);
    content_btn.id = Some("repeat_content_btn".into());
    content_btn.action = Some(toggle(2));
    content_btn.props.insert(
        "repeat".into(),
        Prop::Expr {
            expr: Expr {
                ty: Type::Bool,
                kind: ExprKind::Binding {
                    binding: Binding::Window {
                        field: "touch".into(),
                    },
                },
            },
        },
    );

    let mut icon_btn = element("IconButton", vec![]);
    icon_btn.id = Some("repeat_icon_btn".into());
    icon_btn.action = Some(toggle(3));
    icon_btn.props.insert(
        "icon".into(),
        Prop::Icon {
            name: "plus".into(),
        },
    );
    icon_btn.props.insert(
        "repeat".into(),
        Prop::Expr {
            expr: Expr {
                ty: Type::Bool,
                kind: ExprKind::Literal {
                    value: Value::Bool(true),
                },
            },
        },
    );
    icon_btn
        .props
        .insert("repeat_delay".into(), Prop::Number { value: 0.5 });

    let mut plain_btn = element("Button", vec![]);
    plain_btn.id = Some("plain_repeat_btn".into());
    plain_btn.action = Some(toggle(4));

    let mut plain_icon = element("IconButton", vec![]);
    plain_icon.id = Some("plain_repeat_icon".into());
    plain_icon.action = Some(toggle(4));
    plain_icon.props.insert(
        "icon".into(),
        Prop::Icon {
            name: "minus".into(),
        },
    );

    let code = generate(Node::Element(element(
        "Column",
        vec![
            Node::Element(repeat_btn),
            Node::Element(content_btn),
            Node::Element(icon_btn),
            Node::Element(plain_btn),
            Node::Element(plain_icon),
        ],
    )));
    assert!(!code.contains("unsupported"), "{code}");

    let slice = |needle: &str| {
        let start = code
            .find(needle)
            .unwrap_or_else(|| panic!("missing {needle}: {code}"));
        let end = code[start..]
            .find('\n')
            .map_or(code.len(), |offset| start + offset);
        &code[start..end]
    };

    let rb = slice("\"repeat_btn\"");
    assert!(
        rb.contains(".repeat = [](Ctx const& c) { return Value::Bool(true); }, .repeatDelay = 0.4, .repeatInterval = 0.08"),
        "{rb}"
    );
    let cb = slice("\"repeat_content_btn\"");
    assert!(
        cb.contains(".repeat = [](Ctx const& c) { return c.WindowFlag(\"touch\"); }"),
        "{cb}"
    );
    assert!(!cb.contains(".repeatDelay"), "{cb}");
    assert!(!cb.contains(".repeatInterval"), "{cb}");
    let ib = slice("\"repeat_icon_btn\"");
    assert!(
        ib.contains(".repeat = [](Ctx const& c) { return Value::Bool(true); }, .repeatDelay = 0.5"),
        "{ib}"
    );
    assert!(!ib.contains(".repeatInterval"), "{ib}");
    let pb = slice("\"plain_repeat_btn\"");
    assert!(!pb.contains(".repeat"), "{pb}");
    let pi = slice("\"plain_repeat_icon\"");
    assert!(!pi.contains(".repeat"), "{pi}");

    let runtime = include_str!("../templates/cpp/bern_ui_widgets.inl");
    assert!(runtime.contains("struct ButtonRepeatState"), "{runtime}");
    assert!(runtime.contains("IsPrimaryPointerPress"), "{runtime}");
    assert!(runtime.contains("double repeatDelay = 0.35;"), "{runtime}");
    assert!(
        runtime.contains("double repeatInterval = 0.1;"),
        "{runtime}"
    );
    assert!(
        runtime.contains("win->onDeactivate.push_back(deactivateCb);"),
        "{runtime}"
    );
}

#[test]
fn the_target_lists_the_pointer_and_player_features() {
    let features = bern_backend_winui3::WinUi3Windows.descriptor().features;
    for feature in [
        bern_target_api::feature::POINTER_EVENTS,
        bern_target_api::feature::WHEEL,
        bern_target_api::feature::HOVER,
        bern_target_api::feature::SLIDER_HOVER,
        bern_target_api::feature::PLAYER_STATE,
    ] {
        assert!(features.contains(&feature), "{feature}");
    }
}
