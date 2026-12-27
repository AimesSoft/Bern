use super::*;
use bern_ir::{
    Action, AppInfo, Binding, Element, Expr, ExprKind, FieldRef, IfNode, Languages, SessionDef,
    SessionFieldDef, SourceLocation, Text, Theme, ThemeMode, WindowCatalog,
};
use bern_protocol::{
    CommandPolicy, CommandSpec, EnumDef, ExternalNames, LocalizedText, OperationKind, ParamSpec,
    ProtocolDescriptor, Scope, StateField, Type, VariantDef,
};
use std::collections::BTreeMap;

fn app() -> Application {
    Application {
        ir_version: bern_ir::IR_VERSION,
        app: AppInfo {
            id: "test".into(),
            bundle_id: "test.app".into(),
            name: LocalizedText::default(),
            version: "1".into(),
            icon: None,
            platform_icons: BTreeMap::new(),
            dark_icon: None,
            dark_platform_icons: BTreeMap::new(),
            titlebar_icon: None,
            dark_titlebar_icon: None,
            alternate_icons: BTreeMap::new(),
            publisher: None,
            files_folder: false,
            cleartext_http: false,
            background_audio: false,
            overlays: false,
            photos: false,
            local_network: false,
            opens: Vec::new(),
        },
        languages: Languages {
            supported: vec!["en".into()],
            default: "en".into(),
            strict: true,
        },
        theme: Theme {
            mode: ThemeMode::System,
            brand_seed: None,
            dynamic_color: false,
        },
        protocol: ProtocolDescriptor {
            descriptor_version: 1,
            namespace: "test".into(),
            version: 1,
            types: TypeTable::default(),
            state: vec![],
            commands: vec![],
            events: vec![],
            modules: vec![],
        },
        types: TypeTable::default(),
        sessions: vec![],
        windows: WindowCatalog {
            handle: "Windows".into(),
            primary: "main".into(),
            windows: vec![],
            accent: None,
            palette: None,
            dynamic_color: None,
            appearance: None,
            icon: None,
            font_family: None,
            menu_bar: None,
            status_item: None,
        },
        players: vec![],
        components: vec![],
        texts: vec![],
        resources: vec![],
        layouts: None,
        contracts: vec![],
        style: Default::default(),
        native_files: vec![],
    }
}

fn element(kind: &str) -> Element {
    Element {
        kind: kind.into(),
        id: Some(kind.to_lowercase()),
        path: kind.into(),
        props: BTreeMap::new(),
        template: None,
        children: vec![],
        action: None,
        source: SourceLocation::default(),
        skeleton: None,
    }
}

fn literal_expr(value: Value, ty: Type) -> Expr {
    Expr {
        ty,
        kind: ExprKind::Literal { value },
    }
}

fn dynamic_text(expr: Expr) -> Prop {
    Prop::Text {
        text: Text::Dynamic { expr },
    }
}

fn keyword(value: &str) -> Prop {
    Prop::Keyword {
        value: value.into(),
    }
}

fn command(name: &str, params: &[Type]) -> CommandSpec {
    CommandSpec {
        id: format!("test.{name}"),
        name: name.into(),
        doc: String::new(),
        kind: OperationKind::Command,
        scope: Scope::Engine,
        params: params
            .iter()
            .enumerate()
            .map(|(index, ty)| ParamSpec {
                name: format!("p{index}"),
                ty: ty.clone(),
                doc: String::new(),
            })
            .collect(),
        result: Type::Unit,
        errors: vec![],
        policy: CommandPolicy::default(),
        external: ExternalNames::derive("test", name),
        reads: vec![],
        on: None,
    }
}

#[test]
fn controlled_switch_commits_new_value_without_rewriting_string_arguments() {
    let mut app = app();
    app.protocol.state.push(StateField {
        name: "enabled".into(),
        ty: Type::Bool,
        doc: String::new(),
        content: false,
        stream: false,
        keyed: None,
        per_session: false,
    });
    app.protocol
        .commands
        .push(command("set_enabled", &[Type::Text, Type::Bool]));
    let checked = Expr {
        ty: Type::Bool,
        kind: ExprKind::Binding {
            binding: Binding::Engine {
                field: 0,
                path: vec![],
            },
        },
    };
    let mut switch = element("Switch");
    switch.props.insert(
        "checked".into(),
        Prop::Expr {
            expr: checked.clone(),
        },
    );
    switch.action = Some(Action::Engine {
        command: 0,
        args: vec![
            literal_expr(Value::Text("E.enabled.get()".into()), Type::Text),
            checked,
        ],
    });
    let generated = Generator::new(&app)
        .control_field(&switch, "checked")
        .unwrap();
    assert!(generated.contains("get: () => E.enabled.get()"));
    assert!(generated.contains("peek: () => E.enabled.get()"));
    assert!(
        generated.contains("C.set_enabled(ctx, \"E.enabled.get()\", newValue)"),
        "{generated}"
    );
}

#[test]
fn controlled_popover_waits_for_its_engine_command_completion() {
    let mut app = app();
    app.protocol.state.push(StateField {
        name: "panel".into(),
        ty: Type::Bool,
        doc: String::new(),
        content: false,
        stream: false,
        keyed: None,
        per_session: false,
    });
    app.protocol
        .commands
        .push(command("set_panel", &[Type::Bool]));
    let open = Expr {
        ty: Type::Bool,
        kind: ExprKind::Binding {
            binding: Binding::Engine {
                field: 0,
                path: vec![],
            },
        },
    };
    let mut popover = element("PopoverButton");
    popover
        .props
        .insert("open".into(), Prop::Expr { expr: open.clone() });
    popover.action = Some(Action::Engine {
        command: 0,
        args: vec![open],
    });
    let mut out = Out::default();
    Generator::new(&app).popover_button(&mut out, &popover);
    let generated = out.finish();
    assert!(
        generated.contains("get: () => E.panel.get(), peek: () => E.panel.get()"),
        "{generated}"
    );
    assert!(
        generated.contains("commit: (newValue, done) => { C.set_panel(ctx, newValue, done); }"),
        "{generated}"
    );
}

#[test]
fn explicit_picker_options_keep_live_labels_and_controlled_values() {
    let mut app = app();
    let ty = Type::Enum { name: "Tab".into() };
    app.types.enums.push(EnumDef {
        name: "Tab".into(),
        variants: ["Active", "Completed"]
            .into_iter()
            .map(|name| VariantDef {
                name: name.into(),
                fields: vec![],
                label: None,
            })
            .collect(),
    });
    app.protocol.state.push(StateField {
        name: "tab".into(),
        ty: ty.clone(),
        doc: String::new(),
        content: false,
        stream: false,
        keyed: None,
        per_session: false,
    });
    app.protocol.state.push(StateField {
        name: "count".into(),
        ty: Type::Int,
        doc: String::new(),
        content: false,
        stream: false,
        keyed: None,
        per_session: false,
    });
    app.protocol
        .commands
        .push(command("set_tab", std::slice::from_ref(&ty)));
    let selected = Expr {
        ty: ty.clone(),
        kind: ExprKind::Binding {
            binding: Binding::Engine {
                field: 0,
                path: vec![],
            },
        },
    };
    let mut picker = element("Picker");
    picker.props.insert(
        "selected".into(),
        Prop::Expr {
            expr: selected.clone(),
        },
    );
    picker.props.insert("label_hidden".into(), keyword("true"));
    picker.action = Some(Action::Engine {
        command: 0,
        args: vec![selected],
    });
    let mut option = element("PickerOption");
    option.props.insert(
        "value".into(),
        Prop::Expr {
            expr: Expr {
                ty,
                kind: ExprKind::Variant {
                    variant: 1,
                    fields: vec![],
                },
            },
        },
    );
    option.props.insert(
        "label".into(),
        dynamic_text(Expr {
            ty: Type::Int,
            kind: ExprKind::Binding {
                binding: Binding::Engine {
                    field: 1,
                    path: vec![],
                },
            },
        }),
    );
    picker.children.push(Node::Element(option));
    let mut out = Out::default();
    Generator::new(&app).element(&mut out, &picker);
    let generated = out.finish();
    assert!(
        generated.contains("C.set_tab(ctx, newValue)"),
        "{generated}"
    );
    assert!(
        generated.contains(
            "options: [{ value: 1, name: \"Completed\", label: () => B.int(E.count.get()) }]"
        ),
        "{generated}"
    );
    assert!(generated.contains("labelHidden: true"));
    assert!(!generated.contains("L.Tab"));
}

#[test]
fn sidebar_search_preserves_results_shortcut_and_header() {
    let mut app = app();
    app.sessions.push(SessionDef {
        name: "draft".into(),
        fields: vec![
            SessionFieldDef {
                name: "query".into(),
                ty: Type::Text,
                initial: Value::Text(String::new()),
            },
            SessionFieldDef {
                name: "page".into(),
                ty: Type::Int,
                initial: Value::Int(0),
            },
        ],
    });
    let mut sidebar = element("Sidebar");
    sidebar.props.insert(
        "selection".into(),
        Prop::Field {
            field: FieldRef {
                session: "draft".into(),
                field: 1,
                ty: Type::Int,
            },
        },
    );
    sidebar
        .props
        .insert("width".into(), Prop::Number { value: 240.0 });
    let mut search = element("Search");
    search.props.insert(
        "value".into(),
        Prop::Field {
            field: FieldRef {
                session: "draft".into(),
                field: 0,
                ty: Type::Text,
            },
        },
    );
    search.props.insert("shortcut".into(), keyword("cmd+k"));
    let mut result = element("Text");
    result.props.insert(
        "content".into(),
        dynamic_text(literal_expr(Value::Text("Results".into()), Type::Text)),
    );
    search.children.push(Node::Element(result));
    let mut header = element("SidebarHeader");
    header.children.push(Node::Element(element("Divider")));
    sidebar
        .children
        .extend([Node::Element(search), Node::Element(header)]);
    let mut detail = element("Detail");
    detail.props.insert(
        "titled".into(),
        Prop::Expr {
            expr: literal_expr(Value::Bool(false), Type::Bool),
        },
    );
    let mut split = element("SplitView");
    split
        .children
        .extend([Node::Element(sidebar), Node::Element(detail)]);
    let mut out = Out::default();
    Generator::new(&app).element(&mut out, &split);
    let generated = out.finish();
    assert!(
        generated.contains("content: () => \"Results\""),
        "{generated}"
    );
    assert!(generated.contains("F.shortcut(\"cmd+k\""));
    assert!(
        generated.contains("header: (p, ctx) => {\n    B.Divider(p);"),
        "{generated}"
    );
    assert!(generated.contains("titled: () => false"));
    assert!(generated.contains("width: 240"));
}

#[test]
fn session_control_runs_action_after_updating_its_draft() {
    let mut app = app();
    app.sessions.push(SessionDef {
        name: "draft".into(),
        fields: vec![SessionFieldDef {
            name: "enabled".into(),
            ty: Type::Bool,
            initial: Value::Bool(false),
        }],
    });
    app.protocol.commands.push(command("save", &[Type::Bool]));
    let mut switch = element("Switch");
    switch.props.insert(
        "value".into(),
        Prop::Field {
            field: FieldRef {
                session: "draft".into(),
                field: 0,
                ty: Type::Bool,
            },
        },
    );
    switch.action = Some(Action::Engine {
        command: 0,
        args: vec![Expr {
            ty: Type::Bool,
            kind: ExprKind::Binding {
                binding: Binding::Session {
                    session: "draft".into(),
                    field: 0,
                    path: vec![],
                },
            },
        }],
    });
    let generated = Generator::new(&app)
        .control_field(&switch, "checked")
        .unwrap();
    assert!(
        generated
            .contains("ctx.s.draft.enabled.set(newValue); C.save(ctx, ctx.s.draft.enabled.get());"),
        "{generated}"
    );
}

#[test]
fn chip_pickers_stand_in_their_flow_beside_a_spacer() {
    let mut app = app();
    let ty = Type::Enum {
        name: "Category".into(),
    };
    app.types.enums.push(EnumDef {
        name: "Category".into(),
        variants: ["All", "Tools"]
            .into_iter()
            .map(|name| VariantDef {
                name: name.into(),
                fields: vec![],
                label: None,
            })
            .collect(),
    });
    app.protocol.state.push(StateField {
        name: "category".into(),
        ty: ty.clone(),
        doc: String::new(),
        content: false,
        stream: false,
        keyed: None,
        per_session: false,
    });
    app.protocol
        .commands
        .push(command("set_category", std::slice::from_ref(&ty)));
    let selected = Expr {
        ty,
        kind: ExprKind::Binding {
            binding: Binding::Engine {
                field: 0,
                path: vec![],
            },
        },
    };
    let mut picker = element("Picker");
    picker.props.insert(
        "selected".into(),
        Prop::Expr {
            expr: selected.clone(),
        },
    );
    picker.props.insert("style".into(), keyword("chips"));
    picker.props.insert("label_hidden".into(), keyword("true"));
    picker.action = Some(Action::Engine {
        command: 0,
        args: vec![selected],
    });
    let mut flow = element("Flow");
    flow.children = vec![Node::Element(element("Spacer")), Node::Element(picker)];
    let mut out = Out::default();
    Generator::new(&app).element(&mut out, &flow);
    let generated = out.finish();
    let start = generated.find("B.Flow(").expect("a flow");
    let spacer = generated.find("B.Spacer(").expect("a spacer");
    let chips = generated.find("B.Picker(").expect("a picker");
    assert!(start < spacer && spacer < chips, "{generated}");
    assert!(
        generated[chips..].contains("style: \"chips\""),
        "{generated}"
    );
    assert!(
        generated[chips..].contains("labelHidden: true"),
        "{generated}"
    );
}

#[test]
fn scene_layers_bleed_and_window_buttons_take_no_room() {
    let app = app();
    let number = |value: f64| Prop::Number { value };
    let mut background = element("Positioned");
    for (name, value) in [("x", 0.0), ("y", 0.0), ("width", 1280.0), ("height", 800.0)] {
        background.props.insert(name.into(), number(value));
    }
    background.props.insert(
        "bleed".into(),
        Prop::Expr {
            expr: literal_expr(Value::Bool(true), Type::Bool),
        },
    );
    let mut bar = element("Positioned");
    for (name, value) in [("x", 14.0), ("y", 0.0), ("width", 1246.0), ("height", 64.0)] {
        bar.props.insert(name.into(), number(value));
    }
    let mut row = element("Row");
    row.children = vec![
        Node::Element(element("WindowButtons")),
        Node::Element(element("Spacer")),
    ];
    bar.children = vec![Node::Element(row)];
    let mut scene = element("ScaleBox");
    scene.props.insert("width".into(), number(1280.0));
    scene.props.insert("height".into(), number(800.0));
    scene.children = vec![Node::Element(background), Node::Element(bar)];
    let mut out = Out::default();
    Generator::new(&app).element(&mut out, &scene);
    let generated = out.finish();
    // Each layer places itself in the scene; the background bleeds.
    assert!(
        generated.contains("F.bindLayer(p, ctx, { x: 0, y: 0, width: 1280, height: 800, bleed: () => true }, null);"),
        "{generated}"
    );
    assert!(
        generated.contains("F.bindLayer(p, ctx, { x: 14, y: 0, width: 1246, height: 64 }, null);"),
        "{generated}"
    );
    // A page has no window buttons: nothing stands for them.
    assert!(!generated.contains("WindowButtons"), "{generated}");
    assert!(!generated.contains("unsupported"), "{generated}");
}

#[test]
fn tabs_under_conditions_build_in_the_tab_bar() {
    let mut app = app();
    app.sessions.push(SessionDef {
        name: "draft".into(),
        fields: vec![SessionFieldDef {
            name: "page".into(),
            ty: Type::Int,
            initial: Value::Int(0),
        }],
    });
    let tab = |value: i64, label: &str| {
        let mut tab = element("Tab");
        tab.id = None;
        tab.props.insert(
            "value".into(),
            Prop::Expr {
                expr: literal_expr(Value::Int(value), Type::Int),
            },
        );
        tab.props.insert(
            "label".into(),
            dynamic_text(literal_expr(Value::Text(label.into()), Type::Text)),
        );
        let mut text = element("Text");
        text.id = None;
        text.props.insert(
            "content".into(),
            dynamic_text(literal_expr(
                Value::Text(format!("{label} page")),
                Type::Text,
            )),
        );
        tab.children.push(Node::Element(text));
        Node::Element(tab)
    };
    let mut accessory = element("TabAccessory");
    accessory.id = None;
    accessory.children.push(Node::Element(element("Divider")));
    let mut tabs = element("Tabs");
    tabs.props.insert(
        "selection".into(),
        Prop::Field {
            field: FieldRef {
                session: "draft".into(),
                field: 0,
                ty: Type::Int,
            },
        },
    );
    tabs.props.insert(
        "fallback".into(),
        Prop::Expr {
            expr: literal_expr(Value::Int(2), Type::Int),
        },
    );
    tabs.children.extend([
        Node::If(IfNode {
            branches: vec![(
                literal_expr(Value::Bool(true), Type::Bool),
                vec![tab(0, "Home")],
            )],
            otherwise: vec![],
        }),
        tab(2, "Search"),
        Node::Element(accessory),
    ]);
    let mut out = Out::default();
    Generator::new(&app).element(&mut out, &tabs);
    let generated = out.finish();
    // The tabs build into the bar, the one under the condition too, each
    // with its page; the accessory builds once, beside them.
    assert!(generated.contains("fallback: 2n,"), "{generated}");
    assert!(generated.contains("}, (p, ctx) => {"), "{generated}");
    assert!(
        generated.contains("B.When(p, ctx, () => (true) ? 0 : -1, ["),
        "{generated}"
    );
    assert!(
        generated.contains("B.Tab(p, ctx, { value: 0n, name: \"\", label: () => \"Home\""),
        "{generated}"
    );
    assert!(
        generated.contains("content: () => \"Home page\""),
        "{generated}"
    );
    assert!(
        generated.contains("B.Tab(p, ctx, { value: 2n, name: \"\", label: () => \"Search\""),
        "{generated}"
    );
    assert_eq!(generated.matches("B.Divider(p);").count(), 1, "{generated}");
    assert!(!generated.contains("unsupported"), "{generated}");
}

#[test]
fn styles_set_a_rows_lengths_for_their_platforms_only() {
    use bern_ir::style::{Metric, StyleEffect, StyleRule};
    let mut app = app();
    let rule = |targets: &[&str], base| StyleRule {
        component: "Row".into(),
        variant: Some("brand".into()),
        targets: targets.iter().map(|target| target.to_string()).collect(),
        exempt: vec![],
        base,
        states: vec![],
        settle: None,
        source: SourceLocation::default(),
    };
    let metric = |metric, value| StyleEffect::Metric { metric, value };
    app.style.rules.push(rule(
        &[],
        vec![
            metric(Metric::Gap, Some(5.0)),
            metric(Metric::PaddingX, Some(12.0)),
        ],
    ));
    app.style.rules.push(rule(
        &["browser"],
        vec![metric(Metric::Gap, Some(10.0)), metric(Metric::Width, None)],
    ));
    let mut row = element("Row");
    row.props.insert("variant".into(), keyword("brand"));
    row.props
        .insert("width".into(), Prop::Number { value: 92.0 });
    app.components.push(bern_ir::ComponentDef {
        name: "brand".into(),
        module: vec![],
        params: vec![],
        body: Node::Element(row),
        source: SourceLocation::default(),
        cached: false,
    });
    let generate = |platforms: &[&str]| {
        let app = bern_target_api::style::for_platforms(&app, platforms);
        let Node::Element(row) = &app.components[0].body else {
            unreachable!()
        };
        let mut out = Out::default();
        Generator::new(&app).element(&mut out, row);
        out.finish()
    };
    // The browser's rule after the one for every platform: its gap, the
    // shared padding, and no width of its own.
    let web = generate(&["browser"]);
    assert!(
        web.contains(r#""gap", 10"#) && web.contains(r#""paddingInline", 12"#),
        "{web}"
    );
    assert!(!web.contains("92"), "{web}");
    // Elsewhere the shared rule, and the width the row writes.
    let mac = generate(&["macos"]);
    assert!(
        mac.contains(r#""gap", 5"#) && mac.contains(r#""width", 92"#),
        "{mac}"
    );
}

#[test]
fn a_chip_is_the_webs_pill_and_elsewhere_the_capsule_at_thirty_points() {
    let mut app = app();
    let mut chip = element("Button");
    chip.props.insert("shape".into(), keyword("chip"));
    app.components.push(bern_ir::ComponentDef {
        name: "chips".into(),
        module: vec![],
        params: vec![],
        body: Node::Element(chip),
        source: SourceLocation::default(),
        cached: false,
    });
    let button = |platforms: &[&str]| {
        let app = bern_target_api::style::for_platforms(&app, platforms);
        let Node::Element(button) = &app.components[0].body else {
            unreachable!()
        };
        (
            button.keyword("shape").map(str::to_string),
            button.number("height"),
        )
    };
    assert_eq!(button(&["browser"]), (Some("chip".into()), None));
    assert_eq!(button(&["macos"]), (Some("capsule".into()), Some(30.0)));
}

#[test]
fn a_picture_names_the_one_for_the_dark_appearance() {
    let app = app();
    let mut image = element("Image");
    for (name, resource) in [
        ("source", "logo.svg.png"),
        ("dark_source", "logo.svg.dark.png"),
    ] {
        image.props.insert(
            name.into(),
            Prop::Resource {
                name: resource.into(),
            },
        );
    }
    image
        .props
        .insert("width".into(), Prop::Number { value: 24.0 });
    let mut out = Out::default();
    Generator::new(&app).element(&mut out, &image);
    let generated = out.finish();
    assert!(
        generated.contains(
            r#"F.Image(p, ctx, { source: "logo.svg.png", darkSource: "logo.svg.dark.png", width: 24 });"#
        ),
        "{generated}"
    );
}

#[test]
fn text_ruby_is_bound_metadata_for_plain_and_marked_text() {
    let app = app();
    for marked in [false, true] {
        let mut text = element("Text");
        text.props.insert(
            "content".into(),
            dynamic_text(literal_expr(Value::Text("字𠮷文".into()), Type::Text)),
        );
        text.props.insert(
            "ruby".into(),
            Prop::Expr {
                expr: literal_expr(Value::Text("[[1,2,\"よし\"]]".into()), Type::Text),
            },
        );
        if marked {
            text.props.insert("mark".into(), keyword("accent"));
        }
        let mut out = Out::default();
        Generator::new(&app).element(&mut out, &text);
        let generated = out.finish();
        assert!(generated.contains("ruby:"), "{generated}");
        assert!(generated.contains("よし"), "{generated}");
        assert!(
            generated.contains(if marked { "F.MarkedText" } else { "B.Text" }),
            "{generated}"
        );
    }
}

#[test]
fn navigation_reset_is_an_optional_live_key_getter() {
    let mut app = app();
    app.sessions.push(SessionDef {
        name: "draft".into(),
        fields: vec![SessionFieldDef {
            name: "routes".into(),
            ty: Type::list(Type::Text),
            initial: Value::List(vec![]),
        }],
    });
    let mut navigation = element("Navigation");
    navigation.props.insert(
        "path".into(),
        Prop::Field {
            field: FieldRef {
                session: "draft".into(),
                field: 0,
                ty: Type::list(Type::Text),
            },
        },
    );
    let generate = |navigation: &Element| {
        let mut out = Out::default();
        Generator::new(&app).navigation(&mut out, navigation);
        out.finish()
    };
    let original = generate(&navigation);
    assert!(
        original.contains("path: ctx.s.draft.routes },"),
        "{original}"
    );
    assert!(!original.contains("reset:"));
    for ty in [
        Type::Int,
        Type::Text,
        Type::Enum {
            name: "Page".into(),
        },
    ] {
        navigation.props.insert(
            "reset".into(),
            Prop::Expr {
                expr: Expr {
                    ty: ty.clone(),
                    kind: ExprKind::Binding {
                        binding: Binding::Local {
                            name: "root_key".into(),
                            path: vec![],
                            root: ty,
                        },
                    },
                },
            },
        );
        let generated = generate(&navigation);
        assert!(
            generated.contains("path: ctx.s.draft.routes, reset: () => l_root_key() },"),
            "{generated}"
        );
        assert_eq!(generated.matches("reset:").count(), 1, "{generated}");
    }
    navigation.props.remove("reset");
    assert_eq!(generate(&navigation), original);
}

#[test]
fn touch_gestures_extract_actions_instead_of_rendering_them() {
    use bern_ir::SessionOp;
    let mut app = app();
    app.sessions.push(SessionDef {
        name: "touch".into(),
        fields: vec![
            SessionFieldDef {
                name: "value".into(),
                ty: Type::Float,
                initial: Value::Float(0.5),
            },
            SessionFieldDef {
                name: "active".into(),
                ty: Type::Bool,
                initial: Value::Bool(false),
            },
        ],
    });
    let field = |index, ty| FieldRef {
        session: "touch".into(),
        field: index,
        ty,
    };
    let action = Action::Session {
        field: field(1, Type::Bool),
        op: SessionOp::Toggle,
    };
    let mut double = element("DoubleTap");
    double.action = Some(action.clone());
    let mut button = element("Button");
    button.children.push(Node::Element(double));
    let mut out = Out::default();
    Generator::new(&app).element(&mut out, &button);
    let code = out.finish();
    assert!(code.contains("B.Button("), "{code}");
    assert!(code.contains("doubleTap: () =>"), "{code}");
    assert!(!code.contains("ContentButton"), "{code}");
    button.children.push(Node::Element(element("Spacer")));
    let mut on_commit = element("OnCommit");
    on_commit.action = Some(action);
    let mut swipe = element("Swipe");
    swipe.props.insert(
        "value".into(),
        Prop::Field {
            field: field(0, Type::Float),
        },
    );
    swipe.props.insert(
        "active".into(),
        Prop::Field {
            field: field(1, Type::Bool),
        },
    );
    swipe.props.insert("continuous".into(), keyword("true"));
    swipe.children = vec![Node::Element(button), Node::Element(on_commit)];
    let mut out = Out::default();
    Generator::new(&app).element(&mut out, &swipe);
    let code = out.finish();
    assert!(code.contains("F.Swipe("), "{code}");
    assert!(code.contains("continuous: true"), "{code}");
    assert!(code.contains("active: "), "{code}");
    assert!(code.contains("onCommit: () =>"), "{code}");
    assert!(code.contains("F.ContentButton("), "{code}");
    assert!(!code.contains("F.DoubleTap("));
    assert!(!code.contains("F.OnCommit("));
    let mut brightness = element("ScreenBrightness");
    brightness.props.insert(
        "value".into(),
        Prop::Field {
            field: field(0, Type::Float),
        },
    );
    brightness.props.insert(
        "available".into(),
        Prop::Field {
            field: field(1, Type::Bool),
        },
    );
    let mut out = Out::default();
    Generator::new(&app).element(&mut out, &brightness);
    let code = out.finish();
    assert!(
        code.contains("F.ScreenBrightness(p, ctx, { available:"),
        "{code}"
    );
    assert_eq!(
        Generator::new(&app).expr(&Expr {
            ty: Type::Bool,
            kind: ExprKind::Binding {
                binding: Binding::Window {
                    field: "touch".into()
                }
            }
        }),
        "ctx.win.touch.get()"
    );
    assert_eq!(
        Generator::new(&app).expr(&Expr {
            ty: Type::Bool,
            kind: ExprKind::Binding {
                binding: Binding::Window {
                    field: "low_ram".into()
                }
            }
        }),
        "ctx.win.low_ram.get()"
    );
    assert_eq!(
        Generator::new(&app).expr(&Expr {
            ty: Type::Bool,
            kind: ExprKind::Binding {
                binding: Binding::Window {
                    field: "hovered".into()
                }
            }
        }),
        "ctx.win.hovered.get()"
    );
    let mut outlined = element("Text");
    outlined.props.insert(
        "content".into(),
        dynamic_text(literal_expr(Value::Text("Line".into()), Type::Text)),
    );
    outlined.props.insert(
        "effect".into(),
        Prop::Expr {
            expr: literal_expr(Value::Text("outline".into()), Type::Text),
        },
    );
    let mut out = Out::default();
    Generator::new(&app).nodes(&mut out, &[Node::Element(outlined)]);
    let text_code = out.finish();
    assert!(
        text_code.contains("effect: () => \"outline\""),
        "{text_code}"
    );
    let css = include_str!("../../templates/bern.css");
    assert!(css.contains(".bern-text-effect-shadow"));
    assert!(css.contains(".bern-text-effect-outline"));
}

#[test]
fn pointer_events_attach_to_any_owner_without_rendering() {
    use bern_ir::SessionOp;
    let mut app = app();
    app.sessions.push(SessionDef {
        name: "pointer".into(),
        fields: vec![
            SessionFieldDef {
                name: "flag".into(),
                ty: Type::Bool,
                initial: Value::Bool(false),
            },
            SessionFieldDef {
                name: "hover".into(),
                ty: Type::optional(Type::Float),
                initial: Value::Optional(None),
            },
            SessionFieldDef {
                name: "value".into(),
                ty: Type::Float,
                initial: Value::Float(0.0),
            },
        ],
    });
    let field = |index, ty| FieldRef {
        session: "pointer".into(),
        field: index,
        ty,
    };
    let toggle = Action::Session {
        field: field(0, Type::Bool),
        op: SessionOp::Toggle,
    };
    let event = |kind: &str| {
        let mut event = element(kind);
        event.action = Some(toggle.clone());
        Node::Element(event)
    };
    let mut item = element("MenuItem");
    item.props.insert(
        "label".into(),
        dynamic_text(literal_expr(Value::Text("Remove".into()), Type::Text)),
    );
    item.action = Some(toggle.clone());
    let mut menu = element("ContextMenu");
    menu.children.push(Node::Element(item));
    let mut text = element("Text");
    text.props.insert(
        "content".into(),
        dynamic_text(literal_expr(Value::Text("Clip".into()), Type::Text)),
    );
    let mut column = element("Column");
    column.children = vec![
        Node::Element(text.clone()),
        event("DoubleTap"),
        Node::Element(menu),
        event("WheelUp"),
        event("WheelDown"),
    ];
    let generate = |node: Node| {
        let mut out = Out::default();
        Generator::new(&app).nodes(&mut out, &[node]);
        out.finish()
    };
    let code = generate(Node::Element(column));
    assert!(
        code.contains("F.PointerEvents(p, ctx, { doubleTap: () =>"),
        "{code}"
    );
    assert!(code.contains("menu: [{ id: \"menuitem\""), "{code}");
    assert!(code.contains("wheelUp: () =>"), "{code}");
    assert!(code.contains("wheelDown: () =>"), "{code}");
    assert!(code.contains("B.Stack(p, ctx,"), "{code}");
    assert_eq!(code.matches("B.Text(").count(), 1, "{code}");
    assert!(!code.contains("unsupported"), "{code}");
    assert!(!code.contains("control: true"), "{code}");
    assert!(
        !generate(Node::Element(text.clone())).contains("F.PointerEvents"),
        "an element without events is built as before"
    );

    // A button keeps its own exclusive double tap and takes the wheel.
    let mut button = element("Button");
    button.children = vec![event("DoubleTap"), event("WheelUp")];
    let code = generate(Node::Element(button));
    assert!(
        code.contains("F.PointerEvents(p, ctx, { wheelUp: () =>"),
        "{code}"
    );
    assert!(code.contains("B.Button(p, ctx,"), "{code}");
    assert!(!code.contains("ContentButton"), "{code}");
    assert_eq!(code.matches("doubleTap:").count(), 1, "{code}");

    let mut slider = element("Slider");
    slider.props.insert(
        "value".into(),
        Prop::Field {
            field: field(2, Type::Float),
        },
    );
    slider.props.insert(
        "hover".into(),
        Prop::Field {
            field: field(1, Type::optional(Type::Float)),
        },
    );
    slider
        .props
        .insert("min".into(), Prop::Number { value: 0.0 });
    slider
        .props
        .insert("max".into(), Prop::Number { value: 1.0 });
    slider.children = vec![event("DoubleTap")];
    let code = generate(Node::Element(slider));
    assert!(code.contains("hover: ctx.s.pointer.hover"), "{code}");
    assert!(code.contains("control: true"), "{code}");
    assert!(code.contains("B.Slider(p, ctx,"), "{code}");

    assert_eq!(
        Generator::new(&app).expr(&Expr {
            ty: Type::Float,
            kind: ExprKind::Binding {
                binding: Binding::Player {
                    player: "preview".into(),
                    field: "position".into(),
                },
            },
        }),
        "B.playerState(\"preview\", \"position\")"
    );
    for feature in [
        bern_target_api::feature::POINTER_EVENTS,
        bern_target_api::feature::WHEEL,
        bern_target_api::feature::HOVER,
        bern_target_api::feature::SLIDER_HOVER,
        bern_target_api::feature::PLAYER_STATE,
    ] {
        assert!(crate::FEATURES.contains(&feature), "{feature}");
    }
}

#[test]
fn image_placeholder_hover_and_lazy_row_generation() {
    use bern_ir::{SessionOp, Template};
    use bern_protocol::{FieldDef, RecordDef};

    let mut app = app();
    app.types.records.push(RecordDef {
        name: "Card".into(),
        fields: vec![FieldDef {
            name: "id".into(),
            ty: Type::Int,
            doc: String::new(),
            content: false,
        }],
    });
    app.protocol.state.push(StateField {
        name: "cards".into(),
        ty: Type::List {
            inner: Box::new(Type::Record {
                name: "Card".into(),
            }),
        },
        doc: String::new(),
        content: false,
        stream: false,
        keyed: None,
        per_session: false,
    });
    app.sessions.push(SessionDef {
        name: "ui".into(),
        fields: vec![SessionFieldDef {
            name: "hovered".into(),
            ty: Type::Bool,
            initial: Value::Bool(false),
        }],
    });
    let hover_action = Action::Session {
        field: FieldRef {
            session: "ui".into(),
            field: 0,
            ty: Type::Bool,
        },
        op: SessionOp::Toggle,
    };

    // Image with placeholder + Hover renders only first visual child as 4th arg and extracts Hover.
    let mut hover = element("Hover");
    hover
        .props
        .insert("delay".into(), Prop::Number { value: 0.4 });
    hover.action = Some(hover_action.clone());
    let mut skeleton = element("Skeleton");
    skeleton
        .props
        .insert("width".into(), Prop::Number { value: 120.0 });
    let mut extra = element("Text");
    extra.props.insert(
        "content".into(),
        dynamic_text(literal_expr(Value::Text("Ignored".into()), Type::Text)),
    );
    let mut image = element("Image");
    image.props.insert(
        "source".into(),
        Prop::Resource {
            name: "poster.png".into(),
        },
    );
    image
        .props
        .insert("width".into(), Prop::Number { value: 120.0 });
    image.children = vec![
        Node::Element(hover.clone()),
        Node::Element(skeleton),
        Node::Element(extra),
    ];

    // NavLink with Hover ignores Hover inside children and attaches it via F.PointerEvents.
    let mut nav_link = element("NavLink");
    nav_link.id = Some("card_link".into());
    nav_link.props.insert(
        "route".into(),
        Prop::Expr {
            expr: literal_expr(Value::Text("/detail".into()), Type::Text),
        },
    );
    let mut nav_text = element("Text");
    nav_text.props.insert(
        "content".into(),
        dynamic_text(literal_expr(Value::Text("Detail".into()), Type::Text)),
    );
    nav_link.children = vec![Node::Element(nav_text), Node::Element(hover)];

    // Row(lazy: true) with keyed ForEach generates B.LazyRow.
    let mut item_text = element("Text");
    item_text.props.insert(
        "content".into(),
        dynamic_text(Expr {
            ty: Type::Text,
            kind: ExprKind::Literal {
                value: Value::Text("item".into()),
            },
        }),
    );
    let mut each = element("ForEach");
    each.props.insert(
        "items".into(),
        Prop::Expr {
            expr: Expr {
                ty: Type::List {
                    inner: Box::new(Type::Record {
                        name: "Card".into(),
                    }),
                },
                kind: ExprKind::Binding {
                    binding: Binding::Engine {
                        field: 0,
                        path: Vec::new(),
                    },
                },
            },
        },
    );
    each.props.insert(
        "key".into(),
        Prop::Key {
            field: 0,
            name: "id".into(),
        },
    );
    each.template = Some(Template {
        var: "card".into(),
        ty: Type::Record {
            name: "Card".into(),
        },
    });
    each.children = vec![Node::Element(item_text)];

    let mut lazy_row = element("Row");
    lazy_row.props.insert(
        "lazy".into(),
        Prop::Keyword {
            value: "true".into(),
        },
    );
    lazy_row
        .props
        .insert("gap".into(), Prop::Number { value: 12.0 });
    lazy_row.props.insert(
        "align".into(),
        Prop::Keyword {
            value: "top".into(),
        },
    );
    lazy_row.children = vec![Node::Element(each)];

    let mut out = Out::default();
    Generator::new(&app).nodes(
        &mut out,
        &[
            Node::Element(image),
            Node::Element(nav_link),
            Node::Element(lazy_row),
        ],
    );
    let code = out.finish();
    assert!(
        code.contains("F.PointerEvents(p, ctx, { hover: () =>"),
        "{code}"
    );
    assert!(code.contains("hoverDelay: 0.4"), "{code}");
    assert!(
        code.contains("F.Image(p, ctx, { source: \"poster.png\", width: 120 }, (p, ctx) => {"),
        "{code}"
    );
    assert!(code.contains("B.Skeleton(p, ctx,"), "{code}");
    assert!(
        !code.contains("Ignored"),
        "only first visual child is rendered:\n{code}"
    );
    assert!(
        code.contains("B.NavLink(p, ctx, { id: \"card_link\""),
        "{code}"
    );
    assert!(!code.contains("unsupported Hover"), "{code}");
    assert!(
        code.contains(
            "B.LazyRow(p, ctx, { align: \"top\", items: () => E.cards.get(), key: (v) => v.id }"
        ),
        "{code}"
    );

    // Hover(hovered:) alone and combined with delay: => action, plus Button(window_drag:).
    let hovered_field = FieldRef {
        session: "ui".into(),
        field: 0,
        ty: Type::Bool,
    };
    let mut hover_only = element("Hover");
    hover_only.props.insert(
        "hovered".into(),
        Prop::Field {
            field: hovered_field.clone(),
        },
    );
    let mut row = element("Row");
    row.children = vec![Node::Element(hover_only)];

    let mut hover_combo = element("Hover");
    hover_combo
        .props
        .insert("delay".into(), Prop::Number { value: 0.4 });
    hover_combo.props.insert(
        "hovered".into(),
        Prop::Field {
            field: hovered_field,
        },
    );
    hover_combo.action = Some(hover_action.clone());
    let mut drag_btn = element("Button");
    drag_btn.id = Some("drag".into());
    drag_btn.action = Some(hover_action);
    drag_btn.props.insert(
        "window_drag".into(),
        Prop::Expr {
            expr: literal_expr(Value::Bool(true), Type::Bool),
        },
    );
    drag_btn.children = vec![Node::Element(hover_combo)];

    let mut out = Out::default();
    Generator::new(&app).nodes(&mut out, &[Node::Element(row), Node::Element(drag_btn)]);
    let hover_code = out.finish();
    assert!(
        hover_code.contains("F.PointerEvents(p, ctx, { hovered: ctx.s.ui.hovered },"),
        "{hover_code}"
    );
    assert!(
        hover_code.contains("hoverDelay: 0.4, hovered: ctx.s.ui.hovered }"),
        "{hover_code}"
    );
    assert!(!hover_code.contains("unsupported"), "{hover_code}");
    assert!(
        code.contains("F.bindLength(p, \"gap\", 12, null);"),
        "{code}"
    );
}

#[test]
fn menu_checked_popover_shape_opacity_saturation_color_and_sidebar_collapsed() {
    let mut app = app();
    app.sessions.push(SessionDef {
        name: "draft".into(),
        fields: vec![
            SessionFieldDef {
                name: "tab".into(),
                ty: Type::Text,
                initial: Value::Text("a".into()),
            },
            SessionFieldDef {
                name: "collapsed".into(),
                ty: Type::Bool,
                initial: Value::Bool(false),
            },
            SessionFieldDef {
                name: "ratio".into(),
                ty: Type::Float,
                initial: Value::Float(0.5),
            },
        ],
    });
    let field_ref = |field: usize, ty: Type| Prop::Field {
        field: FieldRef {
            session: "draft".into(),
            field,
            ty,
        },
    };
    let bool_expr = Expr {
        ty: Type::Bool,
        kind: ExprKind::Binding {
            binding: Binding::Session {
                session: "draft".into(),
                field: 1,
                path: Vec::new(),
            },
        },
    };
    let num_expr = Expr {
        ty: Type::Float,
        kind: ExprKind::Binding {
            binding: Binding::Session {
                session: "draft".into(),
                field: 2,
                path: Vec::new(),
            },
        },
    };

    let mut menu = element("Menu");
    menu.id = Some("sort".into());
    let mut item = element("MenuItem");
    item.id = Some("opt".into());
    item.props
        .insert("checked".into(), Prop::Expr { expr: bool_expr });
    menu.children = vec![Node::Element(item)];

    let mut popover = element("PopoverButton");
    popover.id = Some("pop".into());
    popover.props.insert(
        "icon".into(),
        Prop::Icon {
            name: "slider.horizontal.3".into(),
        },
    );
    popover.props.insert(
        "shape".into(),
        Prop::Keyword {
            value: "capsule".into(),
        },
    );
    popover
        .props
        .insert("height".into(), Prop::Number { value: 32.0 });

    let mut label = element("Label");
    label.props.insert(
        "color".into(),
        Prop::Keyword {
            value: "status.success".into(),
        },
    );

    let mut icon_btn = element("IconButton");
    icon_btn.id = Some("fav".into());
    icon_btn.props.insert(
        "icon".into(),
        Prop::Icon {
            name: "heart.fill".into(),
        },
    );
    icon_btn.props.insert(
        "color".into(),
        Prop::Keyword {
            value: "status.error".into(),
        },
    );

    let mut image = element("Image");
    image.props.insert(
        "source".into(),
        Prop::Resource {
            name: "images/cover.png".into(),
        },
    );
    image.props.insert(
        "saturation".into(),
        Prop::Expr {
            expr: num_expr.clone(),
        },
    );

    let mut link_btn = element("Button");
    link_btn.id = Some("visit".into());
    link_btn.props.insert(
        "cursor".into(),
        Prop::Keyword {
            value: "pointer".into(),
        },
    );

    let mut col = element("Column");
    col.props.insert(
        "opacity".into(),
        Prop::Expr {
            expr: num_expr.clone(),
        },
    );
    col.props.insert(
        "animate".into(),
        Prop::Keyword {
            value: "smooth".into(),
        },
    );
    col.children = vec![
        Node::Element(menu),
        Node::Element(popover),
        Node::Element(label),
        Node::Element(icon_btn),
        Node::Element(link_btn),
        Node::Element(image),
    ];

    let mut sidebar = element("Sidebar");
    sidebar
        .props
        .insert("selection".into(), field_ref(0, Type::Text));
    sidebar
        .props
        .insert("collapsed".into(), field_ref(1, Type::Bool));
    let mut detail_footer = element("DetailFooter");
    detail_footer.children = vec![Node::Element(element("Divider"))];
    let mut detail = element("Detail");
    detail.children = vec![Node::Element(col), Node::Element(detail_footer)];
    let mut split = element("SplitView");
    split.children = vec![Node::Element(sidebar), Node::Element(detail)];

    let mut out = Out::default();
    Generator::new(&app).nodes(&mut out, &[Node::Element(split)]);
    let code = out.finish();
    for expected in [
        "collapsed: ctx.s.draft.collapsed",
        "opacity: () => (ctx.s.draft.ratio.get())",
        "opacityMotion: M.smooth",
        "checked: () => Boolean(ctx.s.draft.collapsed.get())",
        "shape: \"capsule\", height: 32",
        "color: \"status.success\"",
        "color: \"status.error\"",
        "cursor: \"pointer\"",
        "saturation: () => (ctx.s.draft.ratio.get())",
        "detailFooter: (p, ctx) => {",
    ] {
        assert!(code.contains(expected), "missing `{expected}`:\n{code}");
    }
}

#[test]
fn scroll_view_passes_page_cross_wheel_and_drag_scroll() {
    let mut app = app();
    app.sessions.push(SessionDef {
        name: "draft".into(),
        fields: vec![
            SessionFieldDef {
                name: "page".into(),
                ty: Type::Int,
                initial: Value::Int(0),
            },
            SessionFieldDef {
                name: "current".into(),
                ty: Type::Int,
                initial: Value::Int(1),
            },
        ],
    });
    let mut scroll = element("ScrollView");
    scroll.props.insert(
        "axis".into(),
        Prop::Keyword {
            value: "horizontal".into(),
        },
    );
    scroll.props.insert(
        "page".into(),
        Prop::Field {
            field: FieldRef {
                session: "draft".into(),
                field: 0,
                ty: Type::Int,
            },
        },
    );
    scroll.props.insert(
        "position".into(),
        Prop::Field {
            field: FieldRef {
                session: "draft".into(),
                field: 1,
                ty: Type::Int,
            },
        },
    );
    scroll.props.insert(
        "wheel".into(),
        Prop::Keyword {
            value: "cross".into(),
        },
    );
    scroll.props.insert(
        "drag_scroll".into(),
        Prop::Expr {
            expr: Expr {
                ty: Type::Bool,
                kind: ExprKind::Literal {
                    value: Value::Bool(true),
                },
            },
        },
    );
    let mut out = Out::default();
    Generator::new(&app).nodes(&mut out, &[Node::Element(scroll)]);
    let code = out.finish();
    for expected in [
        "F.ScrollView(p, ctx,",
        "axis: \"horizontal\"",
        "position: ctx.s.draft.current",
        "page: ctx.s.draft.page",
        "crossWheel: true",
        "dragScroll: true",
    ] {
        assert!(code.contains(expected), "missing `{expected}`:\n{code}");
    }
}

#[test]
fn scroll_view_passes_scroll_to_and_scroll_key() {
    let mut app = app();
    app.sessions.push(SessionDef {
        name: "draft".into(),
        fields: vec![
            SessionFieldDef {
                name: "target".into(),
                ty: Type::Int,
                initial: Value::Int(5),
            },
            SessionFieldDef {
                name: "tick".into(),
                ty: Type::Int,
                initial: Value::Int(0),
            },
        ],
    });
    let mut scroll = element("ScrollView");
    scroll.props.insert(
        "restore_key".into(),
        Prop::Expr {
            expr: Expr {
                ty: Type::Text,
                kind: ExprKind::Literal {
                    value: Value::Text("items".into()),
                },
            },
        },
    );
    scroll.props.insert(
        "scroll_to".into(),
        Prop::Expr {
            expr: Expr {
                ty: Type::Int,
                kind: ExprKind::Binding {
                    binding: Binding::Session {
                        session: "draft".into(),
                        field: 0,
                        path: vec![],
                    },
                },
            },
        },
    );
    scroll.props.insert(
        "scroll_key".into(),
        Prop::Expr {
            expr: Expr {
                ty: Type::Int,
                kind: ExprKind::Binding {
                    binding: Binding::Session {
                        session: "draft".into(),
                        field: 1,
                        path: vec![],
                    },
                },
            },
        },
    );
    scroll
        .props
        .insert("anchor".into(), Prop::Number { value: 0.35 });
    scroll.props.insert(
        "arrival".into(),
        Prop::Keyword {
            value: "nudge".into(),
        },
    );
    let mut out = Out::default();
    Generator::new(&app).nodes(&mut out, &[Node::Element(scroll)]);
    let code = out.finish();
    for expected in [
        "F.ScrollView(p, ctx,",
        "restoreKey: \"items\"",
        "scrollTo: () => ctx.s.draft.target.get()",
        "scrollKey: () => ctx.s.draft.tick.get()",
        "anchor: 0.35",
        "arrival: \"nudge\"",
        "nudgeMotion:",
    ] {
        assert!(code.contains(expected), "missing `{expected}`:\n{code}");
    }
    assert!(
        !code.contains("position:"),
        "unexpected position prop:\n{code}"
    );
}

#[test]
fn scroll_view_passes_clip_prop() {
    let mut app = app();
    app.sessions.push(SessionDef {
        name: "draft".into(),
        fields: vec![SessionFieldDef {
            name: "clipped".into(),
            ty: Type::Bool,
            initial: Value::Bool(true),
        }],
    });

    let mut default_scroll = element("ScrollView");
    default_scroll.props.insert(
        "axis".into(),
        Prop::Keyword {
            value: "horizontal".into(),
        },
    );
    let mut clipped_scroll = element("ScrollView");
    clipped_scroll.props.insert(
        "axis".into(),
        Prop::Keyword {
            value: "horizontal".into(),
        },
    );
    clipped_scroll.props.insert(
        "clip".into(),
        Prop::Expr {
            expr: Expr {
                ty: Type::Bool,
                kind: ExprKind::Literal {
                    value: Value::Bool(true),
                },
            },
        },
    );
    let mut dynamic_scroll = element("ScrollView");
    dynamic_scroll.props.insert(
        "clip".into(),
        Prop::Expr {
            expr: Expr {
                ty: Type::Bool,
                kind: ExprKind::Binding {
                    binding: Binding::Session {
                        session: "draft".into(),
                        field: 0,
                        path: vec![],
                    },
                },
            },
        },
    );

    let mut out = Out::default();
    Generator::new(&app).nodes(
        &mut out,
        &[
            Node::Element(default_scroll),
            Node::Element(clipped_scroll),
            Node::Element(dynamic_scroll),
        ],
    );
    let code = out.finish();
    assert!(
        code.contains("B.ScrollView(p, ctx, { axis: \"horizontal\" },"),
        "{code}"
    );
    assert!(
        code.contains("B.ScrollView(p, ctx, { axis: \"horizontal\", clip: true },"),
        "{code}"
    );
    assert!(
        code.contains("B.ScrollView(p, ctx, { clip: () => ctx.s.draft.clipped.get() },"),
        "{code}"
    );
}

#[test]
fn window_set_palette_checks_and_generates_theme_binding() {
    use crate::WebBrowser;
    use bern_target_api::{Target, TargetConfig};

    let mut app = app();
    app.protocol.state.push(StateField {
        name: "palette".into(),
        ty: Type::Text,
        doc: String::new(),
        content: false,
        stream: false,
        keyed: None,
        per_session: false,
    });
    app.windows.palette = Some(Expr {
        ty: Type::Text,
        kind: ExprKind::Binding {
            binding: Binding::Engine {
                field: 0,
                path: vec![],
            },
        },
    });

    let config = TargetConfig {
        name: "web".into(),
        platform: "browser".into(),
        web_mode: Some("app".into()),
        ..TargetConfig::default()
    };
    let diagnostics = WebBrowser.check(&app, &config);
    assert!(
        diagnostics.is_empty(),
        "expected WindowSet(palette:) to pass check, got: {diagnostics:#?}"
    );

    let strings = crate::strings::tables(&app);
    let single = Generator::new(&app).generate(1, &strings, "app.wasm", "app", "1");
    assert!(
        single.contains("F.theme(null, null, () => E.palette.get());"),
        "missing 3-arg F.theme in generate():\n{single}"
    );

    let split = Generator::new(&app).generate_split(0, &strings, "app.wasm", "app");
    let entry = split
        .iter()
        .find(|(path, _)| path == "src/app.js")
        .map(|(_, content)| content.as_str())
        .expect("src/app.js");
    assert!(
        entry.contains("F.theme(null, null, () => E.palette.get());"),
        "missing 3-arg F.theme in generate_split():\n{entry}"
    );
}

#[test]
fn menu_bar_generates_single_and_split_with_submenus_actions_and_control_flow() {
    use bern_ir::{IfLetNode, MatchArm, MatchBinding, MatchNode, Template};
    use bern_protocol::FieldDef;

    let mut app = app();
    app.types.enums.push(EnumDef {
        name: "Mode".into(),
        variants: vec![
            VariantDef {
                name: "Idle".into(),
                label: None,
                fields: vec![],
            },
            VariantDef {
                name: "Active".into(),
                label: None,
                fields: vec![FieldDef {
                    name: "label".into(),
                    ty: Type::Text,
                    doc: String::new(),
                    content: false,
                }],
            },
        ],
    });
    app.protocol.state.push(StateField {
        name: "can_save".into(),
        ty: Type::Bool,
        doc: String::new(),
        content: false,
        stream: false,
        keyed: None,
        per_session: false,
    });
    app.protocol.state.push(StateField {
        name: "shortcut_key".into(),
        ty: Type::Text,
        doc: String::new(),
        content: false,
        stream: false,
        keyed: None,
        per_session: false,
    });
    app.protocol.state.push(StateField {
        name: "recent".into(),
        ty: Type::List {
            inner: Box::new(Type::Text),
        },
        doc: String::new(),
        content: false,
        stream: false,
        keyed: None,
        per_session: false,
    });
    app.protocol.state.push(StateField {
        name: "active_doc".into(),
        ty: Type::Optional {
            inner: Box::new(Type::Text),
        },
        doc: String::new(),
        content: false,
        stream: false,
        keyed: None,
        per_session: false,
    });
    app.protocol.state.push(StateField {
        name: "mode".into(),
        ty: Type::Enum {
            name: "Mode".into(),
        },
        doc: String::new(),
        content: false,
        stream: false,
        keyed: None,
        per_session: false,
    });
    app.protocol.commands.push(command("run", &[]));
    app.sessions.push(SessionDef {
        name: "draft".into(),
        fields: vec![
            SessionFieldDef {
                name: "open_file".into(),
                ty: Type::Record {
                    name: "File".into(),
                },
                initial: Value::Unit,
            },
            SessionFieldDef {
                name: "save_path".into(),
                ty: Type::Text,
                initial: Value::Text(String::new()),
            },
            SessionFieldDef {
                name: "pasted".into(),
                ty: Type::Text,
                initial: Value::Text(String::new()),
            },
            SessionFieldDef {
                name: "show_grid".into(),
                ty: Type::Bool,
                initial: Value::Bool(false),
            },
        ],
    });

    let engine_expr = |field: usize, ty: Type| Expr {
        ty,
        kind: ExprKind::Binding {
            binding: Binding::Engine {
                field,
                path: vec![],
            },
        },
    };
    let session_expr = |field: usize, ty: Type| Expr {
        ty,
        kind: ExprKind::Binding {
            binding: Binding::Session {
                session: "draft".into(),
                field,
                path: vec![],
            },
        },
    };
    let text_lit = |value: &str| dynamic_text(literal_expr(Value::Text(value.into()), Type::Text));

    let mut open_item = element("CommandItem");
    open_item.id = Some("open".into());
    open_item.props.insert("label".into(), text_lit("Open"));
    open_item.props.insert("shortcut".into(), keyword("cmd+o"));
    open_item.props.insert(
        "pick".into(),
        Prop::Field {
            field: FieldRef {
                session: "draft".into(),
                field: 0,
                ty: Type::Record {
                    name: "File".into(),
                },
            },
        },
    );
    open_item.props.insert("files".into(), keyword("image"));
    open_item.action = Some(Action::Engine {
        command: 0,
        args: vec![],
    });

    let mut save_item = element("CommandItem");
    save_item.id = Some("save".into());
    save_item.props.insert("label".into(), text_lit("Save"));
    save_item.props.insert(
        "shortcut".into(),
        Prop::Expr {
            expr: engine_expr(1, Type::Text),
        },
    );
    save_item.props.insert(
        "enabled".into(),
        Prop::Expr {
            expr: engine_expr(0, Type::Bool),
        },
    );
    save_item.props.insert(
        "save".into(),
        Prop::Field {
            field: FieldRef {
                session: "draft".into(),
                field: 1,
                ty: Type::Text,
            },
        },
    );
    save_item
        .props
        .insert("suggested_name".into(), text_lit("untitled.png"));
    save_item.props.insert("files".into(), keyword("image"));
    save_item.action = Some(Action::Engine {
        command: 0,
        args: vec![],
    });

    let mut paste_item = element("CommandItem");
    paste_item.id = Some("paste".into());
    paste_item.props.insert("label".into(), text_lit("Paste"));
    paste_item.props.insert(
        "paste".into(),
        Prop::Field {
            field: FieldRef {
                session: "draft".into(),
                field: 2,
                ty: Type::Text,
            },
        },
    );
    paste_item.action = Some(Action::Engine {
        command: 0,
        args: vec![],
    });

    let mut recent_item = element("CommandItem");
    recent_item.id = Some("recent_entry".into());
    recent_item.props.insert(
        "label".into(),
        dynamic_text(Expr {
            ty: Type::Text,
            kind: ExprKind::Binding {
                binding: Binding::Local {
                    name: "entry".into(),
                    path: vec![],
                    root: Type::Text,
                },
            },
        }),
    );
    recent_item.action = Some(Action::Engine {
        command: 0,
        args: vec![],
    });

    let mut recent_loop = element("ForEach");
    recent_loop.props.insert(
        "items".into(),
        Prop::Expr {
            expr: engine_expr(
                2,
                Type::List {
                    inner: Box::new(Type::Text),
                },
            ),
        },
    );
    recent_loop.template = Some(Template {
        var: "entry".into(),
        ty: Type::Text,
    });
    recent_loop.children = vec![Node::Element(recent_item)];

    let mut submenu = element("CommandMenu");
    submenu.props.insert("label".into(), text_lit("Recent"));
    submenu.children = vec![Node::Element(recent_loop)];

    let mut file_menu = element("CommandMenu");
    file_menu.props.insert("role".into(), keyword("file"));
    file_menu.children = vec![
        Node::Element(open_item),
        Node::Element(save_item),
        Node::Element(element("Divider")),
        Node::Element(submenu),
    ];

    let mut grid_item = element("CommandItem");
    grid_item.id = Some("grid".into());
    grid_item.props.insert("label".into(), text_lit("Grid"));
    grid_item.props.insert(
        "checked".into(),
        Prop::Expr {
            expr: session_expr(3, Type::Bool),
        },
    );
    grid_item.action = Some(Action::Session {
        field: FieldRef {
            session: "draft".into(),
            field: 3,
            ty: Type::Bool,
        },
        op: bern_ir::SessionOp::Toggle,
    });

    let mut doc_item = element("CommandItem");
    doc_item.id = Some("close_doc".into());
    doc_item.props.insert(
        "label".into(),
        dynamic_text(Expr {
            ty: Type::Text,
            kind: ExprKind::Binding {
                binding: Binding::Local {
                    name: "doc".into(),
                    path: vec![],
                    root: Type::Text,
                },
            },
        }),
    );
    doc_item.action = Some(Action::Engine {
        command: 0,
        args: vec![],
    });

    let mut active_item = element("CommandItem");
    active_item.id = Some("active_mode".into());
    active_item.props.insert(
        "label".into(),
        dynamic_text(Expr {
            ty: Type::Text,
            kind: ExprKind::Binding {
                binding: Binding::Local {
                    name: "label".into(),
                    path: vec![],
                    root: Type::Text,
                },
            },
        }),
    );
    active_item.action = Some(Action::Engine {
        command: 0,
        args: vec![],
    });

    let mut view_menu = element("CommandMenu");
    view_menu.props.insert("role".into(), keyword("view"));
    view_menu.children = vec![
        Node::Element(paste_item),
        Node::If(IfNode {
            branches: vec![(engine_expr(0, Type::Bool), vec![Node::Element(grid_item)])],
            otherwise: vec![],
        }),
        Node::IfLet(IfLetNode {
            var: "doc".into(),
            value: engine_expr(
                3,
                Type::Optional {
                    inner: Box::new(Type::Text),
                },
            ),
            inner: Type::Text,
            then: vec![Node::Element(doc_item)],
            otherwise: vec![],
        }),
        Node::Match(MatchNode {
            value: engine_expr(
                4,
                Type::Enum {
                    name: "Mode".into(),
                },
            ),
            enum_name: "Mode".into(),
            arms: vec![MatchArm {
                variant: Some(1),
                bindings: vec![MatchBinding {
                    name: "label".into(),
                    field: 0,
                    ty: Type::Text,
                }],
                body: vec![Node::Element(active_item)],
            }],
        }),
    ];

    let mut bar = element("MenuBar");
    bar.children = vec![Node::Element(file_menu), Node::Element(view_menu)];
    app.windows.menu_bar = Some(bar);

    let strings = crate::strings::tables(&app);
    assert_eq!(
        strings["en"]["bern.menu.window"],
        serde_json::Value::String("Window".into())
    );

    let single = Generator::new(&app).generate(1, &strings, "app.wasm", "app", "1");
    let split = Generator::new(&app).generate_split(0, &strings, "app.wasm", "app");
    let entry = split
        .iter()
        .find(|(path, _)| path == "src/app.js")
        .map(|(_, content)| content.as_str())
        .expect("src/app.js");

    for (label, code) in [("single", single.as_str()), ("split", entry)] {
        for expected in [
            "function menuBar(ctx) {",
            "menuBar,",
            "role: \"file\"",
            "role: \"view\"",
            "kind: \"submenu\"",
            "kind: \"divider\"",
            "shortcut: \"cmd+o\"",
            "shortcut: () => E.shortcut_key.get()",
            "enabled: () => Boolean(E.can_save.get())",
            "checked: () => Boolean(ctx.s.draft.show_grid.get())",
            "F.pick(\"image\"",
            "F.saveFile(\"image\"",
            "F.paste(",
            "for (const _row of (E.recent.get() ?? []))",
            "if (E.can_save.get()) {",
            "if (_v !== null) {",
            "const _tag = _m.tag;",
            "const l_label = () => _m.fields[0];",
        ] {
            assert!(
                code.contains(expected),
                "{label} missing `{expected}`:\n{code}"
            );
        }
    }

    // `window.menu_bar` reads the reactive window cell on browser targets.
    let mut probe = element("Text");
    probe.props.insert(
        "content".into(),
        dynamic_text(Expr {
            ty: Type::Bool,
            kind: ExprKind::Binding {
                binding: Binding::Window {
                    field: "menu_bar".into(),
                },
            },
        }),
    );
    let mut out = Out::default();
    Generator::new(&app).nodes(&mut out, &[Node::Element(probe)]);
    let expr_js = out.finish();
    assert!(
        expr_js.contains("ctx.win.menu_bar.get()"),
        "expected window.menu_bar binding:\n{expr_js}"
    );
}

#[test]
fn save_action_preserves_full_url_for_text_and_media_source_fields() {
    let mut app = app();
    app.protocol.commands.push(command("run", &[]));
    app.sessions.push(SessionDef {
        name: "draft".into(),
        fields: vec![
            SessionFieldDef {
                name: "out_text".into(),
                ty: Type::Text,
                initial: Value::Text(String::new()),
            },
            SessionFieldDef {
                name: "out_file".into(),
                ty: Type::Record {
                    name: "MediaSource".into(),
                },
                initial: Value::Unit,
            },
        ],
    });

    let text_lit = |value: &str| dynamic_text(literal_expr(Value::Text(value.into()), Type::Text));

    let mut save_text = element("Button");
    save_text.id = Some("save_text".into());
    save_text
        .props
        .insert("label".into(), text_lit("Save Text"));
    save_text.props.insert("files".into(), keyword("image"));
    save_text
        .props
        .insert("suggested_name".into(), text_lit("out.png"));
    save_text.props.insert(
        "save".into(),
        Prop::Field {
            field: FieldRef {
                session: "draft".into(),
                field: 0,
                ty: Type::Text,
            },
        },
    );
    save_text.action = Some(Action::Engine {
        command: 0,
        args: vec![],
    });

    let mut save_media = element("Button");
    save_media.id = Some("save_media".into());
    save_media
        .props
        .insert("label".into(), text_lit("Save Media"));
    save_media.props.insert(
        "save".into(),
        Prop::Field {
            field: FieldRef {
                session: "draft".into(),
                field: 1,
                ty: Type::Record {
                    name: "MediaSource".into(),
                },
            },
        },
    );
    save_media.action = Some(Action::Engine {
        command: 0,
        args: vec![],
    });

    let mut out = Out::default();
    Generator::new(&app).nodes(
        &mut out,
        &[Node::Element(save_text), Node::Element(save_media)],
    );
    let code = out.finish();

    assert!(
        code.contains(
            "F.saveFile(\"image\", () => \"out.png\", (url) => { ctx.s.draft.out_text.set(url);"
        ),
        "Type::Text save field must preserve raw url instead of overwriting with name:\n{code}"
    );
    assert!(
        !code.contains("name || url"),
        "save callback must not discard handle URL via `name || url`:\n{code}"
    );
    assert!(
        code.contains("F.saveFile(\"any\", null, (url) => { ctx.s.draft.out_file.set({ url });"),
        "MediaSource save field must continue wrapping url in an object:\n{code}"
    );
}

#[test]
fn text_align_and_container_max_width_generate_expected_web_calls() {
    let app = app();
    let text_lit = |value: &str| dynamic_text(literal_expr(Value::Text(value.into()), Type::Text));

    let mut plain = element("Text");
    plain.props.insert("content".into(), text_lit("Default"));

    let mut centered = element("Text");
    centered
        .props
        .insert("content".into(), text_lit("Centered"));
    centered.props.insert("align".into(), keyword("center"));

    let mut trailing_marked = element("Text");
    trailing_marked
        .props
        .insert("content".into(), text_lit("Marked"));
    trailing_marked
        .props
        .insert("align".into(), keyword("trailing"));
    trailing_marked
        .props
        .insert("mark".into(), keyword("accent"));

    let mut column = element("Column");
    column
        .props
        .insert("max_width".into(), Prop::Number { value: 480.0 });
    column.children = vec![
        Node::Element(plain),
        Node::Element(centered),
        Node::Element(trailing_marked),
    ];

    let mut row = element("Row");
    row.props
        .insert("max_width".into(), Prop::Number { value: 320.0 });

    let mut plain_col = element("Column");
    plain_col
        .props
        .insert("gap".into(), Prop::Number { value: 8.0 });

    let mut out = Out::default();
    Generator::new(&app).nodes(
        &mut out,
        &[
            Node::Element(column),
            Node::Element(row),
            Node::Element(plain_col),
        ],
    );
    let code = out.finish();

    assert!(
        code.contains("B.Text(p, ctx, { content: () => \"Default\" });"),
        "omitting align must keep default Text output unchanged:\n{code}"
    );
    assert!(
        code.contains("B.Text(p, ctx, { content: () => \"Centered\", align: \"center\" });"),
        "Text(align: center) must pass align prop:\n{code}"
    );
    assert!(
        code.contains("F.MarkedText(p, ctx, { content: () => \"Marked\", mark: \"accent\", align: \"trailing\" });"),
        "MarkedText must forward align prop:\n{code}"
    );
    assert!(
        code.contains("F.bindLength(p, \"maxWidth\", 480, null);"),
        "Column(max_width:) must bind maxWidth:\n{code}"
    );
    assert!(
        code.contains("F.bindLength(p, \"maxWidth\", 320, null);"),
        "Row(max_width:) must bind maxWidth:\n{code}"
    );
    assert_eq!(
        code.matches("\"maxWidth\"").count(),
        2,
        "Column without max_width must not bind maxWidth:\n{code}"
    );

    let css = include_str!("../../templates/bern.css");
    assert!(css.contains(".bern-text-align-leading {\n  text-align: start;\n}"));
    assert!(css.contains(".bern-text-align-center {\n  text-align: center;\n}"));
    assert!(css.contains(".bern-text-align-trailing {\n  text-align: end;\n}"));
}

#[test]
fn text_streaming_generates_streaming_prop_without_affecting_plain_text() {
    let app = app();
    let text_lit = |value: &str| dynamic_text(literal_expr(Value::Text(value.into()), Type::Text));

    let mut plain = element("Text");
    plain.props.insert("content".into(), text_lit("Static"));

    let mut streaming = element("Text");
    streaming
        .props
        .insert("content".into(), text_lit("Live **reply**"));
    streaming.props.insert("markdown".into(), keyword("true"));
    streaming.props.insert(
        "streaming".into(),
        Prop::Expr {
            expr: literal_expr(Value::Bool(true), Type::Bool),
        },
    );

    let mut out = Out::default();
    Generator::new(&app).nodes(&mut out, &[Node::Element(plain), Node::Element(streaming)]);
    let code = out.finish();

    assert!(
        code.contains("B.Text(p, ctx, { content: () => \"Static\" });"),
        "plain Text must stay unchanged when streaming is omitted:\n{code}"
    );
    assert!(
        code.contains("B.Text(p, ctx, { content: () => \"Live **reply**\", markdown: true, streaming: () => (true) });"),
        "Text(streaming:) must pass reactive streaming prop:\n{code}"
    );

    let js = include_str!("../../templates/bern.js");
    assert!(js.contains("function wrapStreamingRange("));
    let css = include_str!("../../templates/bern.css");
    assert!(css.contains("@keyframes bern-stream-fade"));
    assert!(css.contains(".bern-stream-chunk"));
}

#[test]
fn cursor_hidden_decorates_element_and_declares_capability() {
    use bern_target_api::Target;
    assert!(
        crate::WebBrowser
            .descriptor()
            .motion
            .contains(&"cursor_hidden")
    );

    let app = app();
    let text_lit = |value: &str| dynamic_text(literal_expr(Value::Text(value.into()), Type::Text));

    let mut plain = element("Text");
    plain.props.insert("content".into(), text_lit("Visible"));

    let mut hidden = element("Text");
    hidden.props.insert("content".into(), text_lit("Hidden"));
    hidden.props.insert(
        "cursor_hidden".into(),
        Prop::Expr {
            expr: literal_expr(Value::Bool(true), Type::Bool),
        },
    );

    let mut out = Out::default();
    Generator::new(&app).nodes(&mut out, &[Node::Element(plain), Node::Element(hidden)]);
    let code = out.finish();

    assert!(
        code.contains("F.Decorate(p, ctx, { cursorHidden: () => (true) }, (p, ctx) => {"),
        "cursor_hidden must emit Decorate cursorHidden prop:\n{code}"
    );
    assert_eq!(
        code.matches("cursorHidden").count(),
        1,
        "element without cursor_hidden must not emit cursorHidden:\n{code}"
    );

    let features_js = include_str!("../../templates/features.js");
    assert!(features_js.contains("bern-cursor-hidden"));
    let features_css = include_str!("../../templates/features.css");
    assert!(
        features_css.contains(
            ".bern-cursor-hidden,\n.bern-cursor-hidden * {\n  cursor: none !important;\n}"
        )
    );
}

#[test]
fn native_view_emits_single_and_multi_file_modules_and_imports() {
    use bern_ir::ComponentDef;
    use bern_ir::native::{NativeCompanionFile, NativeFileDef};
    use std::path::Path;

    let mut app = app();
    let label = |text: &str| dynamic_text(literal_expr(Value::Text(text.into()), Type::Text));

    let mut single_view = element("NativeView");
    single_view.id = Some("single".into());
    single_view.props.insert("label".into(), label("Single"));
    single_view.props.insert(
        "web".into(),
        Prop::NativeFile {
            path: "ui/src/single.web.js".into(),
        },
    );

    let mut subdir_view = element("NativeView");
    subdir_view.id = Some("surface".into());
    subdir_view.props.insert("label".into(), label("Surface"));
    subdir_view.props.insert(
        "web".into(),
        Prop::NativeFile {
            path: "ui/src/surface.web.js".into(),
        },
    );

    let mut dir_view = element("NativeView");
    dir_view.id = Some("canvas".into());
    dir_view.props.insert("label".into(), label("Canvas"));
    dir_view.props.insert(
        "web".into(),
        Prop::NativeFile {
            path: "ui/src/canvas/mod.web.js".into(),
        },
    );

    let mut col = element("Column");
    col.children = vec![
        Node::Element(single_view),
        Node::Element(subdir_view),
        Node::Element(dir_view),
    ];
    app.components.push(ComponentDef {
        name: "Home".into(),
        module: vec![],
        params: vec![],
        body: Node::Element(col),
        source: SourceLocation::default(),
        cached: false,
    });
    app.native_files = vec![
        NativeFileDef {
            path: "ui/src/single.web.js".into(),
            backend: "web".into(),
            source: "export function mount() { return document.createElement('div'); }".into(),
            companions: vec![],
        },
        NativeFileDef {
            path: "ui/src/surface.web.js".into(),
            backend: "web".into(),
            source: "import { x } from './surface.web/helper.js'; export function mount() { return x(); }".into(),
            companions: vec![NativeCompanionFile {
                path: "ui/src/surface.web/helper.js".into(),
                rel_path: "surface.web/helper.js".into(),
                source: "export const x = () => document.createElement('canvas');".into(),
            }],
        },
        NativeFileDef {
            path: "ui/src/canvas/mod.web.js".into(),
            backend: "web".into(),
            source: "import { draw } from './helper.js'; export function mount() { return draw(); }".into(),
            companions: vec![
                NativeCompanionFile {
                    path: "ui/src/canvas/helper.js".into(),
                    rel_path: "helper.js".into(),
                    source: "export const draw = () => document.createElement('canvas');".into(),
                },
                NativeCompanionFile {
                    path: "ui/src/canvas/theme.css".into(),
                    rel_path: "theme.css".into(),
                    source: ".canvas { width: 100%; }".into(),
                },
            ],
        },
    ];

    let files = super::native::web_native_files(&app, Path::new("/nonexistent"));
    let paths: Vec<String> = files
        .iter()
        .map(|f| f.path.to_string_lossy().replace('\\', "/"))
        .collect();
    assert_eq!(
        paths,
        vec![
            "native/home_single.js",
            "native/home_surface/surface.web.js",
            "native/home_surface/surface.web/helper.js",
            "native/home_canvas/mod.web.js",
            "native/home_canvas/helper.js",
            "native/home_canvas/theme.css",
        ]
    );

    let strings = crate::strings::tables(&app);
    let single_js = Generator::new(&app).generate(1, &strings, "app.wasm", "app", "42");
    assert!(
        single_js.contains("import * as N_home_single from \"./native/home_single.js?v=42\";"),
        "single-file import must stay unchanged:\n{single_js}"
    );
    assert!(
        single_js.contains(
            "import * as N_home_surface from \"./native/home_surface/surface.web.js?v=42\";"
        ),
        "Rule A multi-file import must point to subdir entry:\n{single_js}"
    );
    assert!(
        single_js
            .contains("import * as N_home_canvas from \"./native/home_canvas/mod.web.js?v=42\";"),
        "Rule B multi-file import must point to subdir entry:\n{single_js}"
    );

    let split = Generator::new(&app).generate_split(0, &strings, "app.wasm", "app");
    let home_view = split
        .iter()
        .find(|(path, _)| path == "src/views/Home.js")
        .map(|(_, content)| content.as_str())
        .expect("src/views/Home.js");
    assert!(
        home_view.contains("import * as N_home_single from \"../native/home_single.js\";"),
        "ejected single-file import must stay unchanged:\n{home_view}"
    );
    assert!(
        home_view
            .contains("import * as N_home_surface from \"../native/home_surface/surface.web.js\";"),
        "ejected Rule A import must point to subdir entry:\n{home_view}"
    );
    assert!(
        home_view.contains("import * as N_home_canvas from \"../native/home_canvas/mod.web.js\";"),
        "ejected Rule B import must point to subdir entry:\n{home_view}"
    );
}

#[test]
fn web_runtime_treats_non_positive_text_lines_as_unlimited() {
    let runtime = include_str!("../../templates/bern.js");
    assert!(
        runtime.contains("if (Number.isFinite(n) && n > 0)"),
        "bern.js must guard line clamping on positive finite lines"
    );
    assert!(
        runtime.contains("node.classList.remove(\"bern-text-clamp\")"),
        "bern.js must clear bern-text-clamp when lines <= 0"
    );
    assert!(
        runtime.contains("node.style.removeProperty(\"--bern-text-lines\")"),
        "bern.js must clear --bern-text-lines when lines <= 0"
    );
}

#[test]
fn split_view_detail_top_level_when_opts_into_keep_alive_only_without_transitions() {
    let make_split = |with_transition: bool| {
        let mut application = app();
        application.sessions.push(SessionDef {
            name: "nav".into(),
            fields: vec![SessionFieldDef {
                name: "flag".into(),
                ty: Type::Bool,
                initial: Value::Bool(false),
            }],
        });
        let flag_expr = Expr {
            kind: ExprKind::Literal {
                value: Value::Bool(true),
            },
            ty: Type::Bool,
        };
        let nested_if = Node::If(IfNode {
            branches: vec![(flag_expr.clone(), vec![Node::Element(element("Text"))])],
            otherwise: Vec::new(),
        });
        let mut branch_el = element("Column");
        branch_el.children.push(nested_if);

        let mut second_el = element("Text");
        if with_transition {
            second_el.props.insert(
                "appear".into(),
                Prop::Keyword {
                    value: "fade".into(),
                },
            );
        }

        let top_if = Node::If(IfNode {
            branches: vec![(flag_expr, vec![Node::Element(branch_el)])],
            otherwise: vec![Node::Element(second_el)],
        });

        let mut sidebar = element("Sidebar");
        sidebar.props.insert(
            "selection".into(),
            Prop::Field {
                field: FieldRef {
                    session: "nav".into(),
                    field: 0,
                    ty: Type::Bool,
                },
            },
        );
        let mut detail = element("Detail");
        detail.children.push(top_if);

        let mut split = element("SplitView");
        split.children.push(Node::Element(sidebar));
        split.children.push(Node::Element(detail));

        let mut out = Out::default();
        Generator::new(&application).nodes(&mut out, &[Node::Element(split)]);
        out.finish()
    };

    let plain = make_split(false);
    assert!(
        plain.contains("], { keepAlive: true });"),
        "top-level SplitView Detail switch should enable keepAlive:\n{plain}"
    );
    assert_eq!(
        plain.matches("keepAlive: true").count(),
        1,
        "nested non-page branch inside Detail must not enable keepAlive:\n{plain}"
    );

    let animated = make_split(true);
    assert!(
        !animated.contains("keepAlive: true"),
        "SplitView Detail switch with appear/disappear transition must not enable keepAlive:\n{animated}"
    );
}

#[test]
fn repeat_props_emit_for_button_content_button_and_icon_button() {
    let app = app();
    let bool_expr = |value| Prop::Expr {
        expr: Expr {
            kind: ExprKind::Literal {
                value: Value::Bool(value),
            },
            ty: Type::Bool,
        },
    };

    // Plain Button without repeat emits no repeat props.
    let plain_btn = element("Button");
    let mut out = Out::default();
    Generator::new(&app).element(&mut out, &plain_btn);
    let plain_code = out.finish();
    assert!(plain_code.contains("B.Button("), "{plain_code}");
    assert!(!plain_code.contains("repeat:"), "{plain_code}");
    assert!(!plain_code.contains("repeatDelay:"), "{plain_code}");
    assert!(!plain_code.contains("repeatInterval:"), "{plain_code}");

    // Button with repeat + custom delay/interval.
    let mut repeat_btn = element("Button");
    repeat_btn.props.insert("repeat".into(), bool_expr(true));
    repeat_btn
        .props
        .insert("repeat_delay".into(), Prop::Number { value: 0.5 });
    repeat_btn
        .props
        .insert("repeat_interval".into(), Prop::Number { value: 0.05 });
    let mut out = Out::default();
    Generator::new(&app).element(&mut out, &repeat_btn);
    let btn_code = out.finish();
    assert!(btn_code.contains("B.Button("), "{btn_code}");
    assert!(btn_code.contains("repeat: () => true"), "{btn_code}");
    assert!(btn_code.contains("repeatDelay: 0.5"), "{btn_code}");
    assert!(btn_code.contains("repeatInterval: 0.05"), "{btn_code}");

    // ContentButton with repeat.
    let mut content_btn = element("Button");
    content_btn.props.insert("repeat".into(), bool_expr(true));
    content_btn
        .props
        .insert("repeat_delay".into(), Prop::Number { value: 0.4 });
    content_btn.children.push(Node::Element(element("Text")));
    let mut out = Out::default();
    Generator::new(&app).element(&mut out, &content_btn);
    let content_code = out.finish();
    assert!(content_code.contains("F.ContentButton("), "{content_code}");
    assert!(
        content_code.contains("repeat: () => true"),
        "{content_code}"
    );
    assert!(content_code.contains("repeatDelay: 0.4"), "{content_code}");
    assert!(!content_code.contains("repeatInterval:"), "{content_code}");

    // IconButton with repeat.
    let mut icon_btn = element("IconButton");
    icon_btn.props.insert("repeat".into(), bool_expr(true));
    icon_btn
        .props
        .insert("repeat_interval".into(), Prop::Number { value: 0.08 });
    let mut out = Out::default();
    Generator::new(&app).element(&mut out, &icon_btn);
    let icon_code = out.finish();
    assert!(icon_code.contains("B.IconButton("), "{icon_code}");
    assert!(icon_code.contains("repeat: () => true"), "{icon_code}");
    assert!(icon_code.contains("repeatInterval: 0.08"), "{icon_code}");
    assert!(!icon_code.contains("repeatDelay:"), "{icon_code}");
}
