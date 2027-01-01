//! L2: Automated kitchen-sink IR synthesis, supported-subset / unsupported-probe
//! verification, code generation, and optional compile checking.

use crate::report::{AuditCategory, AuditFinding, AuditSeverity};
use crate::spec_matrix::SpecMatrix;
use bern_ir::spec::{ChildShape, ElementShape, check_shape};
use bern_ir::{
    Action, AppInfo, Application, Binding, Element, Expr, ExprKind, FieldRef, IR_VERSION,
    Languages, LayoutConfig, Node, Presentation, Prop, SessionDef, SessionFieldDef, SessionOp,
    SourceLocation, Text, Theme, ThemeMode, WindowCatalog, WindowChrome, WindowDef, WindowInitial,
    WindowResizable,
};
use bern_protocol::{
    CommandPolicy, CommandSpec, Concurrency, DESCRIPTOR_VERSION, EnumDef, ExternalNames, FieldDef,
    LocalizedText, OperationKind, ParamSpec, ProtocolDescriptor, RecordDef, Retry, Scope,
    StateField, Type, TypeTable, Value, VariantDef,
};
use bern_target_api::{
    BuildContext, Diagnostic, Framework, KitConfig, Severity, Target, TargetConfig,
    TargetDescriptor, feature,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Configuration for running an L2 target conformance audit.
#[derive(Clone, Debug)]
pub struct L2Options {
    pub target_config: TargetConfig,
    /// Path to Bern's `crates/` directory (used when generating Rust targets / compiling).
    pub framework_crates_dir: Option<PathBuf>,
    /// Optional GPUI kit configuration to pass through `BuildRequest`.
    pub kit: Option<KitConfig>,
    /// When true and generating a Rust/GPUI project, run `cargo check` on the generated crate.
    pub compile: bool,
    /// Optional shared `CARGO_TARGET_DIR` for compile checks.
    pub cargo_target_dir: Option<PathBuf>,
    /// Optional cap on how many unsupported component probes to run (None = run all).
    pub max_unsupported_probes: Option<usize>,
}

impl Default for L2Options {
    fn default() -> Self {
        Self {
            target_config: TargetConfig {
                name: "audit".into(),
                platform: "macos".into(),
                ..TargetConfig::default()
            },
            framework_crates_dir: None,
            kit: None,
            compile: false,
            cargo_target_dir: None,
            max_unsupported_probes: None,
        }
    }
}

/// Summary of an L2 target check / generate / compile audit.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct L2Result {
    pub target_id: String,
    pub supported_check_errors: usize,
    pub supported_check_warnings: usize,
    pub unsupported_probes_run: usize,
    pub silent_unsupported_components: Vec<String>,
    pub generated_files: usize,
    pub compiled: Option<bool>,
    pub findings: Vec<AuditFinding>,
}

/// Build a canonical, shape-valid kitchen-sink [`Application`] covering core layout
/// containers, interactive controls, keyword variants, controlled inputs, session drafts,
/// menus, popovers, modals, tables, search, tabs, forms, and visual feedback elements.
pub fn build_kitchen_sink_app() -> Application {
    let types = build_types();
    let protocol = build_protocol(types.clone());
    let sessions = build_sessions();
    let mut texts = Vec::new();

    let loc = || SourceLocation {
        file: "audit_kitchen_sink.rs".into(),
        line: 1,
        column: 1,
    };

    let mut reg_text = |key: &str, en: &str| -> Text {
        let lt = localized(key, en);
        texts.push(lt.clone());
        Text::Localized {
            text: lt,
            args: Vec::new(),
        }
    };

    let engine_counter = Expr {
        kind: ExprKind::Binding {
            binding: Binding::Engine {
                field: 0,
                path: Vec::new(),
            },
        },
        ty: Type::Int,
    };
    let engine_enabled = Expr {
        kind: ExprKind::Binding {
            binding: Binding::Engine {
                field: 1,
                path: Vec::new(),
            },
        },
        ty: Type::Bool,
    };
    let engine_title = Expr {
        kind: ExprKind::Binding {
            binding: Binding::Engine {
                field: 2,
                path: Vec::new(),
            },
        },
        ty: Type::Text,
    };
    let engine_progress = Expr {
        kind: ExprKind::Binding {
            binding: Binding::Engine {
                field: 3,
                path: Vec::new(),
            },
        },
        ty: Type::Float,
    };
    let engine_items = Expr {
        kind: ExprKind::Binding {
            binding: Binding::Engine {
                field: 5,
                path: Vec::new(),
            },
        },
        ty: Type::list(Type::Record {
            name: "AuditRow".into(),
        }),
    };

    let draft_text = FieldRef {
        session: "AuditDraft".into(),
        field: 0,
        ty: Type::Text,
    };
    let draft_flag = FieldRef {
        session: "AuditDraft".into(),
        field: 1,
        ty: Type::Bool,
    };
    let draft_slider = FieldRef {
        session: "AuditDraft".into(),
        field: 2,
        ty: Type::Float,
    };
    let draft_mode = FieldRef {
        session: "AuditDraft".into(),
        field: 3,
        ty: Type::Enum {
            name: "AuditMode".into(),
        },
    };
    let draft_tab = FieldRef {
        session: "AuditDraft".into(),
        field: 4,
        ty: Type::Enum {
            name: "AuditTab".into(),
        },
    };
    let draft_selected_keys = FieldRef {
        session: "AuditDraft".into(),
        field: 5,
        ty: Type::list(Type::Text),
    };
    let draft_search = FieldRef {
        session: "AuditDraft".into(),
        field: 6,
        ty: Type::Text,
    };
    let draft_modal = FieldRef {
        session: "AuditDraft".into(),
        field: 7,
        ty: Type::Bool,
    };
    let draft_number = FieldRef {
        session: "AuditDraft".into(),
        field: 8,
        ty: Type::Float,
    };

    let increment_action = Action::Engine {
        command: 0,
        args: Vec::new(),
    };
    let set_title_action = Action::Engine {
        command: 1,
        args: vec![Expr {
            kind: ExprKind::Binding {
                binding: Binding::Session {
                    session: "AuditDraft".into(),
                    field: 0,
                    path: Vec::new(),
                },
            },
            ty: Type::Text,
        }],
    };
    let toggle_draft_modal = Action::Session {
        field: draft_modal.clone(),
        op: SessionOp::Toggle,
    };

    // Build rich interactive children inside a scrollable primary Column.
    let mut children: Vec<Node> = Vec::new();

    // 1. Typography & indicators
    let mut heading = make_el("Text", "main.heading", loc());
    heading.props.insert(
        "content".into(),
        Prop::Text {
            text: reg_text("audit.heading", "Audit Kitchen Sink"),
        },
    );
    heading.props.insert(
        "style".into(),
        Prop::Keyword {
            value: "title".into(),
        },
    );
    heading.props.insert(
        "emphasis".into(),
        Prop::Keyword {
            value: "primary".into(),
        },
    );
    heading
        .props
        .insert("lines".into(), Prop::Number { value: 2.0 });
    heading.props.insert(
        "bold".into(),
        Prop::Expr {
            expr: engine_enabled.clone(),
        },
    );
    children.push(Node::Element(heading));

    let mut status_text = make_el("Text", "main.status_text", loc());
    status_text.props.insert(
        "content".into(),
        Prop::Text {
            text: Text::Dynamic {
                expr: engine_title.clone(),
            },
        },
    );
    children.push(Node::Element(status_text));

    let mut label = make_el("Label", "main.label", loc());
    label.props.insert(
        "title".into(),
        Prop::Text {
            text: reg_text("audit.label", "System Status"),
        },
    );
    label.props.insert(
        "icon".into(),
        Prop::Icon {
            name: "checkmark.circle".into(),
        },
    );
    children.push(Node::Element(label));

    let mut progress = make_el("Progress", "main.progress", loc());
    progress.props.insert(
        "value".into(),
        Prop::Expr {
            expr: engine_progress.clone(),
        },
    );
    children.push(Node::Element(progress));

    let mut badge = make_el("Badge", "main.badge", loc());
    badge.props.insert(
        "content".into(),
        Prop::Text {
            text: Text::Dynamic {
                expr: engine_counter.clone(),
            },
        },
    );
    children.push(Node::Element(badge));

    let divider = make_el("Divider", "main.divider", loc());
    children.push(Node::Element(divider));

    // 2. Action buttons (primary, secondary, icon, menu, popover)
    let mut actions_row = make_el("Row", "main.actions_row", loc());
    actions_row
        .props
        .insert("gap".into(), Prop::Number { value: 8.0 });

    for (idx, prominence) in ["primary", "secondary", "plain"].iter().enumerate() {
        let mut btn = make_el("Button", &format!("main.btn_{prominence}"), loc());
        btn.id = Some(format!("btn_{prominence}"));
        btn.props.insert(
            "id".into(),
            Prop::Id {
                value: format!("btn_{prominence}"),
            },
        );
        btn.props.insert(
            "label".into(),
            Prop::Text {
                text: reg_text(&format!("audit.btn.{idx}"), &format!("Action {prominence}")),
            },
        );
        btn.props.insert(
            "prominence".into(),
            Prop::Keyword {
                value: (*prominence).into(),
            },
        );
        btn.action = Some(increment_action.clone());
        actions_row.children.push(Node::Element(btn));
    }

    let mut icon_btn = make_el("IconButton", "main.icon_btn", loc());
    icon_btn.id = Some("icon_refresh".into());
    icon_btn.props.insert(
        "id".into(),
        Prop::Id {
            value: "icon_refresh".into(),
        },
    );
    icon_btn.props.insert(
        "icon".into(),
        Prop::Icon {
            name: "arrow.clockwise".into(),
        },
    );
    icon_btn.props.insert(
        "label".into(),
        Prop::Text {
            text: reg_text("audit.refresh", "Refresh"),
        },
    );
    icon_btn.action = Some(increment_action.clone());
    actions_row.children.push(Node::Element(icon_btn));

    let mut menu_item = make_el("MenuItem", "main.menu.item0", loc());
    menu_item.id = Some("menu_inc".into());
    menu_item.props.insert(
        "id".into(),
        Prop::Id {
            value: "menu_inc".into(),
        },
    );
    menu_item.props.insert(
        "label".into(),
        Prop::Text {
            text: reg_text("audit.menu.inc", "Increment"),
        },
    );
    menu_item.action = Some(increment_action.clone());

    let mut menu = make_el("Menu", "main.menu", loc());
    menu.id = Some("main_menu".into());
    menu.props.insert(
        "id".into(),
        Prop::Id {
            value: "main_menu".into(),
        },
    );
    menu.props.insert(
        "label".into(),
        Prop::Text {
            text: reg_text("audit.menu", "More"),
        },
    );
    menu.children.push(Node::Element(menu_item));
    actions_row.children.push(Node::Element(menu));

    let mut pop_text = make_el("Text", "main.popover.body", loc());
    pop_text.props.insert(
        "content".into(),
        Prop::Text {
            text: reg_text("audit.popover.body", "Popover content"),
        },
    );
    let mut popover = make_el("PopoverButton", "main.popover", loc());
    popover.id = Some("popover_btn".into());
    popover.props.insert(
        "id".into(),
        Prop::Id {
            value: "popover_btn".into(),
        },
    );
    popover.props.insert(
        "label".into(),
        Prop::Text {
            text: reg_text("audit.popover.label", "Details"),
        },
    );
    popover.children.push(Node::Element(pop_text));
    actions_row.children.push(Node::Element(popover));

    actions_row.children.push(Node::Element(make_el(
        "Spacer",
        "main.actions_spacer",
        loc(),
    )));
    children.push(Node::Element(actions_row));

    // 3. Interactive inputs: Switch, TextInput, Slider, Picker, NumberInput, Search
    let mut form_section = make_el("Section", "main.form.sec0", loc());
    form_section.props.insert(
        "title".into(),
        Prop::Text {
            text: reg_text("audit.section.inputs", "Interactive Controls"),
        },
    );

    let mut switch_el = make_el("Switch", "main.switch", loc());
    switch_el.id = Some("toggle_flag".into());
    switch_el.props.insert(
        "id".into(),
        Prop::Id {
            value: "toggle_flag".into(),
        },
    );
    switch_el.props.insert(
        "label".into(),
        Prop::Text {
            text: reg_text("audit.switch", "Enable feature"),
        },
    );
    switch_el.props.insert(
        "value".into(),
        Prop::Field {
            field: draft_flag.clone(),
        },
    );
    form_section.children.push(Node::Element(switch_el));

    let mut input_el = make_el("TextInput", "main.text_input", loc());
    input_el.id = Some("note_input".into());
    input_el.props.insert(
        "id".into(),
        Prop::Id {
            value: "note_input".into(),
        },
    );
    input_el.props.insert(
        "label".into(),
        Prop::Text {
            text: reg_text("audit.input.label", "Note"),
        },
    );
    input_el.props.insert(
        "value".into(),
        Prop::Field {
            field: draft_text.clone(),
        },
    );
    input_el.props.insert(
        "prompt".into(),
        Prop::Text {
            text: reg_text("audit.input.prompt", "Enter note"),
        },
    );
    input_el.action = Some(set_title_action);
    form_section.children.push(Node::Element(input_el));

    let mut slider_el = make_el("Slider", "main.slider", loc());
    slider_el.id = Some("volume_slider".into());
    slider_el.props.insert(
        "id".into(),
        Prop::Id {
            value: "volume_slider".into(),
        },
    );
    slider_el.props.insert(
        "label".into(),
        Prop::Text {
            text: reg_text("audit.slider", "Level"),
        },
    );
    slider_el.props.insert(
        "value".into(),
        Prop::Field {
            field: draft_slider.clone(),
        },
    );
    slider_el
        .props
        .insert("min".into(), Prop::Number { value: 0.0 });
    slider_el
        .props
        .insert("max".into(), Prop::Number { value: 100.0 });
    slider_el
        .props
        .insert("step".into(), Prop::Number { value: 1.0 });
    form_section.children.push(Node::Element(slider_el));

    let mut picker_el = make_el("Picker", "main.picker", loc());
    picker_el.id = Some("mode_picker".into());
    picker_el.props.insert(
        "id".into(),
        Prop::Id {
            value: "mode_picker".into(),
        },
    );
    picker_el.props.insert(
        "label".into(),
        Prop::Text {
            text: reg_text("audit.picker", "Mode"),
        },
    );
    picker_el.props.insert(
        "value".into(),
        Prop::Field {
            field: draft_mode.clone(),
        },
    );
    form_section.children.push(Node::Element(picker_el));

    let mut num_el = make_el("NumberInput", "main.number_input", loc());
    num_el.id = Some("count_input".into());
    num_el.props.insert(
        "id".into(),
        Prop::Id {
            value: "count_input".into(),
        },
    );
    num_el.props.insert(
        "label".into(),
        Prop::Text {
            text: reg_text("audit.number", "Quantity"),
        },
    );
    num_el.props.insert(
        "value".into(),
        Prop::Field {
            field: draft_number.clone(),
        },
    );
    num_el
        .props
        .insert("min".into(), Prop::Number { value: 0.0 });
    num_el
        .props
        .insert("max".into(), Prop::Number { value: 999.0 });
    form_section.children.push(Node::Element(num_el));

    let mut form_el = make_el("Form", "main.form", loc());
    form_el.children.push(Node::Element(form_section));
    children.push(Node::Element(form_el));

    // 4. Search
    let mut search_el = make_el("Search", "main.search", loc());
    search_el.id = Some("main_search".into());
    search_el.props.insert(
        "id".into(),
        Prop::Id {
            value: "main_search".into(),
        },
    );
    search_el.props.insert(
        "value".into(),
        Prop::Field {
            field: draft_search.clone(),
        },
    );
    search_el.props.insert(
        "prompt".into(),
        Prop::Text {
            text: reg_text("audit.search.prompt", "Search items"),
        },
    );
    children.push(Node::Element(search_el));

    // 5. Tabs
    let mut tab0_body = make_el("Text", "main.tabs.t0.text", loc());
    tab0_body.props.insert(
        "content".into(),
        Prop::Text {
            text: reg_text("audit.tab.overview.body", "Overview tab content"),
        },
    );
    let mut tab0 = make_el("Tab", "main.tabs.t0", loc());
    tab0.props.insert(
        "value".into(),
        Prop::Expr {
            expr: Expr {
                kind: ExprKind::Variant {
                    variant: 0,
                    fields: Vec::new(),
                },
                ty: Type::Enum {
                    name: "AuditTab".into(),
                },
            },
        },
    );
    tab0.props.insert(
        "label".into(),
        Prop::Text {
            text: reg_text("audit.tab.overview", "Overview"),
        },
    );
    tab0.children.push(Node::Element(tab0_body));

    let mut tab1_body = make_el("Text", "main.tabs.t1.text", loc());
    tab1_body.props.insert(
        "content".into(),
        Prop::Text {
            text: reg_text("audit.tab.details.body", "Details tab content"),
        },
    );
    let mut tab1 = make_el("Tab", "main.tabs.t1", loc());
    tab1.props.insert(
        "value".into(),
        Prop::Expr {
            expr: Expr {
                kind: ExprKind::Variant {
                    variant: 1,
                    fields: Vec::new(),
                },
                ty: Type::Enum {
                    name: "AuditTab".into(),
                },
            },
        },
    );
    tab1.props.insert(
        "label".into(),
        Prop::Text {
            text: reg_text("audit.tab.details", "Details"),
        },
    );
    tab1.children.push(Node::Element(tab1_body));

    let mut tabs = make_el("Tabs", "main.tabs", loc());
    tabs.id = Some("main_tabs".into());
    tabs.props.insert(
        "id".into(),
        Prop::Id {
            value: "main_tabs".into(),
        },
    );
    tabs.props.insert(
        "selection".into(),
        Prop::Field {
            field: draft_tab.clone(),
        },
    );
    tabs.children.push(Node::Element(tab0));
    tabs.children.push(Node::Element(tab1));
    children.push(Node::Element(tabs));

    // 6. Table
    let mut col_name_text = make_el("Text", "main.table.col0.cell", loc());
    col_name_text.props.insert(
        "content".into(),
        Prop::Text {
            text: Text::Dynamic {
                expr: Expr {
                    kind: ExprKind::Binding {
                        binding: Binding::Local {
                            name: "row".into(),
                            path: vec![1],
                            root: Type::Record {
                                name: "AuditRow".into(),
                            },
                        },
                    },
                    ty: Type::Text,
                },
            },
        },
    );
    let mut col_name = make_el("TableColumn", "main.table.col0", loc());
    col_name.props.insert(
        "title".into(),
        Prop::Text {
            text: reg_text("audit.table.name", "Name"),
        },
    );
    col_name.children.push(Node::Element(col_name_text));

    let mut table = make_el("Table", "main.table", loc());
    table.id = Some("audit_table".into());
    table.props.insert(
        "id".into(),
        Prop::Id {
            value: "audit_table".into(),
        },
    );
    table.props.insert(
        "label".into(),
        Prop::Text {
            text: reg_text("audit.table.label", "Audit Rows"),
        },
    );
    table.props.insert(
        "items".into(),
        Prop::Expr {
            expr: engine_items.clone(),
        },
    );
    table.props.insert(
        "key".into(),
        Prop::Key {
            field: 0,
            name: "id".into(),
        },
    );
    table.props.insert(
        "selection".into(),
        Prop::Field {
            field: draft_selected_keys.clone(),
        },
    );
    table.template = Some(bern_ir::Template {
        var: "row".into(),
        ty: Type::Record {
            name: "AuditRow".into(),
        },
    });
    table.children.push(Node::Element(col_name));
    children.push(Node::Element(table));

    // 7. Disclosure, EmptyState, Skeleton, Modal
    let mut disc_child = make_el("Text", "main.disclosure.child", loc());
    disc_child.props.insert(
        "content".into(),
        Prop::Text {
            text: reg_text("audit.disclosure.body", "Advanced section"),
        },
    );
    let mut disclosure = make_el("Disclosure", "main.disclosure", loc());
    disclosure.id = Some("adv_disclosure".into());
    disclosure.props.insert(
        "id".into(),
        Prop::Id {
            value: "adv_disclosure".into(),
        },
    );
    disclosure.props.insert(
        "label".into(),
        Prop::Text {
            text: reg_text("audit.disclosure.label", "Advanced"),
        },
    );
    disclosure.children.push(Node::Element(disc_child));
    children.push(Node::Element(disclosure));

    let mut empty = make_el("EmptyState", "main.empty_state", loc());
    empty.props.insert(
        "title".into(),
        Prop::Text {
            text: reg_text("audit.empty.title", "No items"),
        },
    );
    empty.props.insert(
        "message".into(),
        Prop::Text {
            text: reg_text("audit.empty.content", "Items will appear here."),
        },
    );
    children.push(Node::Element(empty));

    let mut skel = make_el("Skeleton", "main.skeleton", loc());
    skel.props
        .insert("width".into(), Prop::Number { value: 160.0 });
    skel.props
        .insert("height".into(), Prop::Number { value: 18.0 });
    children.push(Node::Element(skel));

    let mut modal_close = make_el("Button", "main.modal.close", loc());
    modal_close.id = Some("close_modal".into());
    modal_close.props.insert(
        "id".into(),
        Prop::Id {
            value: "close_modal".into(),
        },
    );
    modal_close.props.insert(
        "label".into(),
        Prop::Text {
            text: reg_text("audit.modal.close", "Close"),
        },
    );
    modal_close.action = Some(toggle_draft_modal);

    let mut modal = make_el("Modal", "main.modal", loc());
    modal
        .props
        .insert("width".into(), Prop::Number { value: 420.0 });
    modal.children.push(Node::Element(modal_close));
    children.push(Node::Element(modal));

    let mut root_column = make_el("Column", "main.root_column", loc());
    root_column
        .props
        .insert("gap".into(), Prop::Number { value: 12.0 });
    root_column
        .props
        .insert("padding".into(), Prop::Number { value: 16.0 });
    root_column.children = children;

    let mut scroll = make_el("ScrollView", "main.scroll", loc());
    scroll.children.push(Node::Element(root_column));

    let primary_title = localized("audit.window.main", "Audit Window");
    texts.push(primary_title.clone());
    let app_name = localized("audit.app.name", "Audit Suite");
    texts.push(app_name.clone());

    let primary_window = WindowDef {
        id: "main".into(),
        title: primary_title,
        initial: WindowInitial::Open,
        presentation: Presentation::Auto,
        role: bern_ir::WindowRole::Standard,
        overlay: None,
        width: Some(960.0),
        height: Some(720.0),
        min_width: Some(480.0),
        min_height: Some(360.0),
        max_width: None,
        max_height: None,
        resizable: WindowResizable::Both,
        content: Node::Element(scroll),
        sessions: vec!["AuditDraft".into()],
        close: None,
        chrome: WindowChrome::Standard,
        always_on_top: None,
        hide_on_deactivate: None,
        snap_to_edges: None,
        skip_taskbar: false,
        multi: false,
        backdrop: None,
        appearance: None,
        dynamic_height: None,
        persist_frame: false,
        hover_leave_delay: None,
        attach_to: None,
        attach_edge: None,
        attach_gap: 0.0,
        attach_inset: 0.0,
        pass_through: false,
        no_activate: false,
        shown: None,
        immersive: None,
        idle_after: None,
        idle_enabled: None,
        landscape: None,
        keep_screen_on: None,
    };

    Application {
        ir_version: IR_VERSION,
        app: AppInfo {
            id: "bern-audit-suite".into(),
            bundle_id: "com.bern.audit.suite".into(),
            name: app_name,
            version: "0.1.0".into(),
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
            brand_seed: Some(bern_ir::Srgb {
                red: 0x3B,
                green: 0x6A,
                blue: 0xA8,
            }),
            dynamic_color: false,
        },
        protocol,
        types,
        sessions,
        windows: WindowCatalog {
            handle: "AuditWindows".into(),
            primary: "main".into(),
            windows: vec![primary_window],
            accent: None,
            palette: None,
            dynamic_color: None,
            appearance: None,
            icon: None,
            font_family: None,
            menu_bar: None,
            status_item: None,
        },
        players: Vec::new(),
        components: Vec::new(),
        texts,
        resources: Vec::new(),
        layouts: Some(LayoutConfig {
            compact_below: 600.0,
            medium_below: None,
            expanded_below: None,
        }),
        contracts: Vec::new(),
        style: bern_ir::style::StyleSheet::default(),
        native_files: Vec::new(),
    }
}

/// Validate every element in `app` against `bern_ir::spec::check_shape`.
pub fn validate_app_shapes(app: &Application) -> Vec<String> {
    let mut errors = Vec::new();
    for window in &app.windows.windows {
        validate_node_shape(&window.content, Some("Window"), true, &mut errors);
    }
    for component in &app.components {
        validate_node_shape(&component.body, None, true, &mut errors);
    }
    if let Some(menu_bar) = &app.windows.menu_bar {
        validate_element_shape(menu_bar, Some("WindowSet"), false, &mut errors);
    }
    if let Some(status_item) = &app.windows.status_item {
        validate_element_shape(status_item, Some("WindowSet"), false, &mut errors);
    }
    errors
}

fn validate_node_shape(node: &Node, parent: Option<&str>, is_root: bool, errors: &mut Vec<String>) {
    match node {
        Node::Element(el) => validate_element_shape(el, parent, is_root, errors),
        Node::Component(_) => {}
        Node::If(n) => {
            for (_, branch) in &n.branches {
                for child in branch {
                    validate_node_shape(child, parent, false, errors);
                }
            }
            for child in &n.otherwise {
                validate_node_shape(child, parent, false, errors);
            }
        }
        Node::IfLet(n) => {
            for child in &n.then {
                validate_node_shape(child, parent, false, errors);
            }
            for child in &n.otherwise {
                validate_node_shape(child, parent, false, errors);
            }
        }
        Node::Match(n) => {
            for arm in &n.arms {
                for child in &arm.body {
                    validate_node_shape(child, parent, false, errors);
                }
            }
        }
    }
}

fn validate_element_shape(
    el: &Element,
    parent: Option<&str>,
    is_root: bool,
    errors: &mut Vec<String>,
) {
    let prop_names: Vec<&str> = el.props.keys().map(String::as_str).collect();
    let keywords: Vec<(&str, &str)> = el
        .props
        .iter()
        .filter_map(|(k, v)| match v {
            Prop::Keyword { value } => Some((k.as_str(), value.as_str())),
            _ => None,
        })
        .collect();
    let child_shapes = if el.children.is_empty() {
        None
    } else {
        Some(
            el.children
                .iter()
                .map(|child| match child {
                    Node::Element(sub) => ChildShape::Element(sub.kind.as_str()),
                    _ => ChildShape::Other,
                })
                .collect(),
        )
    };
    let shape = ElementShape {
        name: el.kind.as_str(),
        props: prop_names,
        keywords,
        has_template: el.template.is_some(),
        children: child_shapes,
        has_action: el.action.is_some(),
        parent,
        is_root,
    };
    for err in check_shape(&shape) {
        errors.push(format!("{} ({}): {}", el.kind, el.path, err.message));
    }
    for child in &el.children {
        validate_node_shape(child, Some(el.kind.as_str()), false, errors);
    }
}

/// Prune [`build_kitchen_sink_app`] to only the components and features declared
/// supported by `desc`, yielding a shape-valid application for positive L2 testing.
pub fn build_supported_subset_app(desc: &TargetDescriptor) -> Application {
    let mut app = build_kitchen_sink_app();
    let supported_components: BTreeSet<&str> = desc.components.iter().copied().collect();
    let supported_features: BTreeSet<&str> = desc.features.iter().copied().collect();

    if !supported_features.contains(feature::SIZE_CLASSES) {
        app.layouts = None;
    }

    for window in &mut app.windows.windows {
        if let Some(pruned) =
            prune_node(&window.content, &supported_components, &supported_features)
        {
            window.content = pruned;
        } else {
            // Minimal fallback when even ScrollView is unsupported.
            let mut col = make_el(
                "Column",
                "main.fallback_column",
                SourceLocation {
                    file: "audit_kitchen_sink.rs".into(),
                    line: 1,
                    column: 1,
                },
            );
            let mut txt = make_el(
                "Text",
                "main.fallback_text",
                SourceLocation {
                    file: "audit_kitchen_sink.rs".into(),
                    line: 1,
                    column: 1,
                },
            );
            txt.props.insert(
                "content".into(),
                Prop::Text {
                    text: Text::Localized {
                        text: localized("audit.fallback", "Audit"),
                        args: Vec::new(),
                    },
                },
            );
            col.children.push(Node::Element(txt));
            window.content = Node::Element(col);
        }
    }

    app
}

fn prune_node(node: &Node, components: &BTreeSet<&str>, features: &BTreeSet<&str>) -> Option<Node> {
    match node {
        Node::Element(el) => prune_element(el, components, features).map(Node::Element),
        other => Some(other.clone()),
    }
}

fn prune_element(
    el: &Element,
    components: &BTreeSet<&str>,
    features: &BTreeSet<&str>,
) -> Option<Element> {
    if !components.contains(el.kind.as_str()) {
        return None;
    }

    // Feature-gated components
    if el.kind == "Table" && !features.contains(feature::TABLE) {
        return None;
    }
    if el.kind == "PopoverButton" && !features.contains(feature::POPOVER_BUTTON) {
        return None;
    }
    if el.kind == "Modal" && !features.contains(feature::MODAL_FLOW_TIMER) {
        return None;
    }
    if el.kind == "Search" && !features.contains(feature::PAGE_SEARCH) {
        return None;
    }

    let mut out = el.clone();

    // Feature-gated props
    if out.kind == "Text" {
        if !features.contains(feature::TEXT_LINES) {
            out.props.remove("lines");
            out.props.remove("line_height");
        }
        if !features.contains(feature::TEXT_BOLD) {
            out.props.remove("bold");
        }
    }

    // Feature-gated session actions
    if matches!(out.action, Some(Action::Session { .. }))
        && !features.contains(feature::SESSION_ACTIONS)
    {
        out.action = Some(Action::Engine {
            command: 0,
            args: Vec::new(),
        });
    }

    out.children = out
        .children
        .iter()
        .filter_map(|child| prune_node(child, components, features))
        .collect();

    // Preserve structural child invariants (`ScrollView`, `Table`, `Menu`, `PopoverButton`, `Modal`, `Tabs`, `Disclosure`, `Form`, `Section`).
    match out.kind.as_str() {
        "ScrollView" | "Disclosure" | "Modal" => {
            if out.children.len() != 1 {
                return None;
            }
        }
        "Table" => {
            let has_col = out
                .children
                .iter()
                .any(|c| matches!(c, Node::Element(e) if e.kind == "TableColumn"));
            if !has_col {
                return None;
            }
        }
        "Menu" | "PopoverButton" | "Tabs" | "Form" | "Section" if out.children.is_empty() => {
            return None;
        }
        _ => {}
    }

    Some(out)
}

/// Build minimal shape-valid probe applications for components that `desc` does NOT
/// claim to support, so `target.check()` can be verified to reject them instead of
/// silently ignoring unsupported components.
pub fn build_unsupported_probe_apps(desc: &TargetDescriptor) -> Vec<(String, Application)> {
    let spec = SpecMatrix::canonical();
    let supported: BTreeSet<&str> = desc.components.iter().copied().collect();
    let mut probes = Vec::new();

    for comp in &spec.components {
        if supported.contains(comp.name.as_str()) {
            continue;
        }
        if let Some(app) = build_single_component_probe(&comp.name) {
            probes.push((comp.name.clone(), app));
        }
    }

    probes
}

fn build_single_component_probe(kind: &str) -> Option<Application> {
    let loc = SourceLocation {
        file: "audit_probe.rs".into(),
        line: 1,
        column: 1,
    };
    let mut app = build_minimal_shell_app();
    let draft_text = FieldRef {
        session: "AuditDraft".into(),
        field: 0,
        ty: Type::Text,
    };
    let draft_num = FieldRef {
        session: "AuditDraft".into(),
        field: 8,
        ty: Type::Float,
    };
    let text_prop = |s: &str| Prop::Text {
        text: Text::Localized {
            text: localized(format!("probe.{kind}.{s}"), s),
            args: Vec::new(),
        },
    };
    let dummy_text_node = || {
        let mut t = make_el("Text", "probe.child_text", loc.clone());
        t.props.insert("content".into(), text_prop("Child"));
        Node::Element(t)
    };

    let probe_el = match kind {
        "Video" => {
            let mut el = make_el("Video", "probe.video", loc.clone());
            el.id = Some("probe_video".into());
            el.props.insert(
                "id".into(),
                Prop::Id {
                    value: "probe_video".into(),
                },
            );
            el.props
                .insert("player".into(), Prop::Player { id: "main".into() });
            app.players.push(bern_ir::PlayerDef {
                id: "main".into(),
                doc: String::new(),
            });
            el
        }
        "WebPage" => {
            let mut el = make_el("WebPage", "probe.webpage", loc.clone());
            el.props.insert(
                "url".into(),
                Prop::Expr {
                    expr: Expr {
                        kind: ExprKind::Literal {
                            value: Value::Text("https://example.com".into()),
                        },
                        ty: Type::Text,
                    },
                },
            );
            el
        }
        "Skeleton" => {
            let mut el = make_el("Skeleton", "probe.skeleton", loc.clone());
            el.props
                .insert("width".into(), Prop::Number { value: 120.0 });
            el.props
                .insert("height".into(), Prop::Number { value: 16.0 });
            el
        }
        "Badge" => {
            let mut el = make_el("Badge", "probe.badge", loc.clone());
            el.props.insert("content".into(), text_prop("1"));
            el
        }
        "Avatar" => {
            let mut el = make_el("Avatar", "probe.avatar", loc.clone());
            el.props.insert("label".into(), text_prop("User"));
            el
        }
        "Banner" => {
            let mut el = make_el("Banner", "probe.banner", loc.clone());
            el.props.insert("content".into(), text_prop("Notice"));
            el
        }
        "NumberInput" => {
            let mut el = make_el("NumberInput", "probe.number_input", loc.clone());
            el.id = Some("probe_num".into());
            el.props.insert(
                "id".into(),
                Prop::Id {
                    value: "probe_num".into(),
                },
            );
            el.props.insert("label".into(), text_prop("Count"));
            el.props
                .insert("value".into(), Prop::Field { field: draft_num });
            el
        }
        "ColorPicker" => {
            let mut el = make_el("ColorPicker", "probe.color_picker", loc.clone());
            el.id = Some("probe_color".into());
            el.props.insert(
                "id".into(),
                Prop::Id {
                    value: "probe_color".into(),
                },
            );
            el.props.insert("label".into(), text_prop("Color"));
            el.props
                .insert("value".into(), Prop::Field { field: draft_text });
            el
        }
        "ShortcutInput" => {
            let mut el = make_el("ShortcutInput", "probe.shortcut_input", loc.clone());
            el.id = Some("probe_shortcut".into());
            el.props.insert(
                "id".into(),
                Prop::Id {
                    value: "probe_shortcut".into(),
                },
            );
            el.props.insert("label".into(), text_prop("Key"));
            el.props.insert(
                "current".into(),
                Prop::Expr {
                    expr: Expr {
                        kind: ExprKind::Literal {
                            value: Value::Text("cmd+k".into()),
                        },
                        ty: Type::Text,
                    },
                },
            );
            el.action = Some(Action::Engine {
                command: 0,
                args: Vec::new(),
            });
            el
        }
        "DatePicker" => {
            let mut el = make_el("DatePicker", "probe.date_picker", loc.clone());
            el.id = Some("probe_date".into());
            el.props.insert(
                "id".into(),
                Prop::Id {
                    value: "probe_date".into(),
                },
            );
            el.props.insert("label".into(), text_prop("Date"));
            el.props
                .insert("value".into(), Prop::Field { field: draft_text });
            el
        }
        "TimePicker" => {
            let mut el = make_el("TimePicker", "probe.time_picker", loc.clone());
            el.id = Some("probe_time".into());
            el.props.insert(
                "id".into(),
                Prop::Id {
                    value: "probe_time".into(),
                },
            );
            el.props.insert("label".into(), text_prop("Time"));
            el.props
                .insert("value".into(), Prop::Field { field: draft_text });
            el
        }
        "PopoverButton" => {
            let mut el = make_el("PopoverButton", "probe.popover", loc.clone());
            el.id = Some("probe_pop".into());
            el.props.insert(
                "id".into(),
                Prop::Id {
                    value: "probe_pop".into(),
                },
            );
            el.props.insert("label".into(), text_prop("Open"));
            el.children.push(dummy_text_node());
            el
        }
        "Modal" => {
            let mut el = make_el("Modal", "probe.modal", loc.clone());
            el.props
                .insert("width".into(), Prop::Number { value: 360.0 });
            el.children.push(dummy_text_node());
            el
        }
        "BottomSheet" => {
            let mut el = make_el("BottomSheet", "probe.bottom_sheet", loc.clone());
            el.children.push(dummy_text_node());
            el
        }
        "Tooltip" => {
            let mut el = make_el("Tooltip", "probe.tooltip", loc.clone());
            el.props.insert("content".into(), text_prop("Tip"));
            el.children.push(dummy_text_node());
            el
        }
        "Marquee" => {
            let mut el = make_el("Marquee", "probe.marquee", loc.clone());
            el.props
                .insert("duration".into(), Prop::Number { value: 4.0 });
            el.children.push(dummy_text_node());
            el
        }
        "Flow" => {
            let mut el = make_el("Flow", "probe.flow", loc.clone());
            el.children.push(dummy_text_node());
            el
        }
        "ScaleBox" => {
            let mut el = make_el("ScaleBox", "probe.scale_box", loc.clone());
            el.props
                .insert("width".into(), Prop::Number { value: 320.0 });
            el.props
                .insert("height".into(), Prop::Number { value: 180.0 });
            el.children.push(dummy_text_node());
            el
        }
        "SplitPane" => {
            let mut el = make_el("SplitPane", "probe.split_pane", loc.clone());
            el.id = Some("probe_split".into());
            el.props.insert(
                "id".into(),
                Prop::Id {
                    value: "probe_split".into(),
                },
            );
            el.children.push(dummy_text_node());
            el.children.push(dummy_text_node());
            el
        }
        "Canvas" => {
            let mut el = make_el("Canvas", "probe.canvas", loc.clone());
            el.props
                .insert("width".into(), Prop::Number { value: 100.0 });
            el.props
                .insert("height".into(), Prop::Number { value: 100.0 });
            el
        }
        _ => return None,
    };

    if let Node::Element(root) = &mut app.windows.windows[0].content {
        root.children.push(Node::Element(probe_el));
    }

    Some(app)
}

/// Run L2 conformance verification against a registered [`Target`]:
/// 1. Check the supported subset IR (`target.check` should yield zero errors).
/// 2. Run reverse probes for unsupported components (`target.check` must emit diagnostics).
/// 3. Run code generation (`target.generate_with` must succeed with non-empty output).
/// 4. Optionally run `cargo check` for generated Rust/GPUI applications when `options.compile` is true.
pub fn run_l2_target_audit(target: &dyn Target, options: &L2Options) -> L2Result {
    let desc = target.descriptor();
    let mut findings = Vec::new();

    // Step 1: Positive check on supported subset
    let supported_app = build_supported_subset_app(&desc);
    let shape_errors = validate_app_shapes(&supported_app);
    for err in shape_errors {
        findings.push(AuditFinding::new(
            "L200",
            AuditSeverity::Defect,
            AuditCategory::Defect,
            desc.id,
            format!("synthesized supported-subset IR failed shape validation: {err}"),
        ));
    }

    let check_diags: Vec<Diagnostic> = target.check(&supported_app, &options.target_config);
    let mut supported_check_errors = 0usize;
    let mut supported_check_warnings = 0usize;
    for diag in &check_diags {
        match diag.severity {
            Severity::Error => {
                supported_check_errors += 1;
                findings.push(AuditFinding::new(
                    "L201",
                    AuditSeverity::Defect,
                    AuditCategory::Defect,
                    desc.id,
                    format!(
                        "target `{}` rejected its own declared-supported subset: {}",
                        desc.id, diag.message
                    ),
                ));
            }
            Severity::Warning => {
                supported_check_warnings += 1;
            }
            Severity::Note => {}
        }
    }

    // Step 2: Reverse probes for unsupported components
    let mut probes = build_unsupported_probe_apps(&desc);
    if let Some(limit) = options.max_unsupported_probes {
        probes.truncate(limit);
    }
    let unsupported_probes_run = probes.len();
    let mut silent_unsupported_components = Vec::new();
    for (comp_name, probe_app) in &probes {
        let diags = target.check(probe_app, &options.target_config);
        if diags.is_empty() {
            silent_unsupported_components.push(comp_name.clone());
            findings.push(
                AuditFinding::new(
                    "L202",
                    AuditSeverity::Defect,
                    AuditCategory::Defect,
                    format!("{}:component:{comp_name}", desc.id),
                    format!(
                        "target `{}` does not list `{comp_name}` in `descriptor().components`, yet `target.check()` silently accepted it without any diagnostic",
                        desc.id
                    ),
                )
                .with_remediation(
                    "Ensure `check_common` runs in `target.check()` or add the component to `TargetDescriptor::components` if supported.",
                ),
            );
        }
    }

    // Step 3: Code generation
    let tmp_dir = make_temp_dir("bern-audit-l2");
    let framework = match &options.framework_crates_dir {
        Some(dir) => Framework::Path(dir.clone()),
        None => Framework::Registry(env!("CARGO_PKG_VERSION").into()),
    };
    let context = BuildContext {
        project_dir: tmp_dir.clone(),
        workspace_dir: tmp_dir.clone(),
        output_dir: tmp_dir.join("out"),
        target: options.target_config.clone(),
        protocol_package: "audit-protocol".into(),
        protocol_path: tmp_dir.join("protocol"),
        protocol_module: "audit_protocol::audit".into(),
        engine_package: "audit-core".into(),
        engine_path: tmp_dir.join("core"),
        engine_type: "audit_core::AuditEngine".into(),
        modules: Vec::new(),
        framework,
        release: false,
    };
    let mut request = context.with_agent(None);
    request.kit = options.kit.as_ref();

    let mut generated_files = 0usize;
    let mut compiled = None;

    match target.generate_with(&supported_app, &request) {
        Ok(files) => {
            generated_files = files.len();
            if files.is_empty() {
                findings.push(AuditFinding::new(
                    "L203",
                    AuditSeverity::Defect,
                    AuditCategory::Defect,
                    desc.id,
                    format!(
                        "target `{}` generated zero files for supported subset",
                        desc.id
                    ),
                ));
            } else if options.compile && matches!(desc.ui, "gpui" | "gpui-md3e" | "gtk") {
                let out_dir = tmp_dir.join("generated");
                let mut write_ok = true;
                for file in &files {
                    let full = out_dir.join(&file.path);
                    if let Some(parent) = full.parent()
                        && let Err(err) = std::fs::create_dir_all(parent)
                    {
                        findings.push(AuditFinding::new(
                            "L205",
                            AuditSeverity::Defect,
                            AuditCategory::Runtime,
                            desc.id,
                            format!("failed to stage generated directory: {err}"),
                        ));
                        write_ok = false;
                        break;
                    }
                    if let Err(err) = std::fs::write(&full, &file.contents) {
                        findings.push(AuditFinding::new(
                            "L205",
                            AuditSeverity::Defect,
                            AuditCategory::Runtime,
                            desc.id,
                            format!(
                                "failed to write generated file `{}`: {err}",
                                file.path.display()
                            ),
                        ));
                        write_ok = false;
                        break;
                    }
                }
                if write_ok && out_dir.join("Cargo.toml").exists() {
                    let mut cmd = Command::new("cargo");
                    cmd.arg("check")
                        .arg("--manifest-path")
                        .arg(out_dir.join("Cargo.toml"));
                    if let Some(target_dir) = &options.cargo_target_dir {
                        cmd.env("CARGO_TARGET_DIR", target_dir);
                    }
                    match cmd.output() {
                        Ok(output) if output.status.success() => {
                            compiled = Some(true);
                        }
                        Ok(output) => {
                            compiled = Some(false);
                            let stderr = String::from_utf8_lossy(&output.stderr);
                            let snippet: String =
                                stderr.lines().take(12).collect::<Vec<_>>().join("\n");
                            findings.push(AuditFinding::new(
                                "L206",
                                AuditSeverity::Defect,
                                AuditCategory::Defect,
                                desc.id,
                                format!("generated crate failed `cargo check`:\n{snippet}"),
                            ));
                        }
                        Err(err) => {
                            compiled = Some(false);
                            findings.push(AuditFinding::new(
                                "L206",
                                AuditSeverity::Defect,
                                AuditCategory::Runtime,
                                desc.id,
                                format!("failed to invoke `cargo check`: {err}"),
                            ));
                        }
                    }
                }
            }
        }
        Err(diags) => {
            for diag in diags {
                findings.push(AuditFinding::new(
                    "L204",
                    AuditSeverity::Defect,
                    AuditCategory::Defect,
                    desc.id,
                    format!("target `{}` generation failed: {}", desc.id, diag.message),
                ));
            }
        }
    }

    let _ = std::fs::remove_dir_all(&tmp_dir);

    L2Result {
        target_id: desc.id.to_string(),
        supported_check_errors,
        supported_check_warnings,
        unsupported_probes_run,
        silent_unsupported_components,
        generated_files,
        compiled,
        findings,
    }
}

fn build_minimal_shell_app() -> Application {
    let types = build_types();
    let protocol = build_protocol(types.clone());
    let sessions = build_sessions();
    let title = localized("probe.win", "Probe");
    let app_name = localized("probe.app", "Probe App");
    let root = make_el(
        "Column",
        "probe.root",
        SourceLocation {
            file: "audit_probe.rs".into(),
            line: 1,
            column: 1,
        },
    );

    Application {
        ir_version: IR_VERSION,
        app: AppInfo {
            id: "bern-audit-probe".into(),
            bundle_id: "com.bern.audit.probe".into(),
            name: app_name.clone(),
            version: "0.1.0".into(),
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
        protocol,
        types,
        sessions,
        windows: WindowCatalog {
            handle: "ProbeWindows".into(),
            primary: "main".into(),
            windows: vec![WindowDef {
                id: "main".into(),
                title: title.clone(),
                initial: WindowInitial::Open,
                presentation: Presentation::Auto,
                role: bern_ir::WindowRole::Standard,
                overlay: None,
                width: Some(640.0),
                height: Some(480.0),
                min_width: None,
                min_height: None,
                max_width: None,
                max_height: None,
                resizable: WindowResizable::Both,
                content: Node::Element(root),
                sessions: vec!["AuditDraft".into()],
                close: None,
                chrome: WindowChrome::Standard,
                always_on_top: None,
                hide_on_deactivate: None,
                snap_to_edges: None,
                skip_taskbar: false,
                multi: false,
                backdrop: None,
                appearance: None,
                dynamic_height: None,
                persist_frame: false,
                hover_leave_delay: None,
                attach_to: None,
                attach_edge: None,
                attach_gap: 0.0,
                attach_inset: 0.0,
                pass_through: false,
                no_activate: false,
                shown: None,
                immersive: None,
                idle_after: None,
                idle_enabled: None,
                landscape: None,
                keep_screen_on: None,
            }],
            accent: None,
            palette: None,
            dynamic_color: None,
            appearance: None,
            icon: None,
            font_family: None,
            menu_bar: None,
            status_item: None,
        },
        players: Vec::new(),
        components: Vec::new(),
        texts: vec![title, app_name],
        resources: Vec::new(),
        layouts: None,
        contracts: Vec::new(),
        style: bern_ir::style::StyleSheet::default(),
        native_files: Vec::new(),
    }
}

fn build_types() -> TypeTable {
    TypeTable {
        enums: vec![
            EnumDef {
                name: "AuditMode".into(),
                variants: vec![
                    VariantDef {
                        name: "Compact".into(),
                        fields: Vec::new(),
                        label: Some(localized("audit.mode.compact", "Compact")),
                    },
                    VariantDef {
                        name: "Comfortable".into(),
                        fields: Vec::new(),
                        label: Some(localized("audit.mode.comfortable", "Comfortable")),
                    },
                ],
            },
            EnumDef {
                name: "AuditTab".into(),
                variants: vec![
                    VariantDef {
                        name: "Overview".into(),
                        fields: Vec::new(),
                        label: Some(localized("audit.tab.enum.0", "Overview")),
                    },
                    VariantDef {
                        name: "Details".into(),
                        fields: Vec::new(),
                        label: Some(localized("audit.tab.enum.1", "Details")),
                    },
                ],
            },
        ],
        records: vec![RecordDef {
            name: "AuditRow".into(),
            fields: vec![
                FieldDef {
                    name: "id".into(),
                    ty: Type::Text,
                    doc: String::new(),
                    content: true,
                },
                FieldDef {
                    name: "name".into(),
                    ty: Type::Text,
                    doc: String::new(),
                    content: true,
                },
            ],
        }],
    }
}

fn build_protocol(types: TypeTable) -> ProtocolDescriptor {
    ProtocolDescriptor {
        descriptor_version: DESCRIPTOR_VERSION,
        namespace: "audit".into(),
        version: 1,
        types,
        state: vec![
            StateField {
                name: "counter".into(),
                ty: Type::Int,
                doc: String::new(),
                content: false,
                stream: false,
                keyed: None,
                per_session: false,
            },
            StateField {
                name: "enabled".into(),
                ty: Type::Bool,
                doc: String::new(),
                content: false,
                stream: false,
                keyed: None,
                per_session: false,
            },
            StateField {
                name: "title".into(),
                ty: Type::Text,
                doc: String::new(),
                content: true,
                stream: false,
                keyed: None,
                per_session: false,
            },
            StateField {
                name: "progress".into(),
                ty: Type::Float,
                doc: String::new(),
                content: false,
                stream: false,
                keyed: None,
                per_session: false,
            },
            StateField {
                name: "mode".into(),
                ty: Type::Enum {
                    name: "AuditMode".into(),
                },
                doc: String::new(),
                content: false,
                stream: false,
                keyed: None,
                per_session: false,
            },
            StateField {
                name: "items".into(),
                ty: Type::list(Type::Record {
                    name: "AuditRow".into(),
                }),
                doc: String::new(),
                content: false,
                stream: false,
                keyed: Some("id".into()),
                per_session: false,
            },
        ],
        commands: vec![
            CommandSpec {
                id: "audit.increment".into(),
                name: "increment".into(),
                doc: "Increment counter".into(),
                kind: OperationKind::Command,
                scope: Scope::Engine,
                params: Vec::new(),
                result: Type::Unit,
                errors: Vec::new(),
                policy: CommandPolicy {
                    concurrency: Concurrency::Serial,
                    retry: Retry::Idempotent,
                    cancellable: false,
                },
                external: ExternalNames::derive("audit", "increment"),
                reads: Vec::new(),
                on: None,
            },
            CommandSpec {
                id: "audit.set_title".into(),
                name: "set_title".into(),
                doc: "Update title".into(),
                kind: OperationKind::Command,
                scope: Scope::Engine,
                params: vec![ParamSpec {
                    name: "title".into(),
                    ty: Type::Text,
                    doc: String::new(),
                }],
                result: Type::Unit,
                errors: Vec::new(),
                policy: CommandPolicy {
                    concurrency: Concurrency::Serial,
                    retry: Retry::Idempotent,
                    cancellable: false,
                },
                external: ExternalNames::derive("audit", "set_title"),
                reads: Vec::new(),
                on: None,
            },
        ],
        events: Vec::new(),
        modules: Vec::new(),
    }
}

fn build_sessions() -> Vec<SessionDef> {
    vec![SessionDef {
        name: "AuditDraft".into(),
        fields: vec![
            SessionFieldDef {
                name: "note".into(),
                ty: Type::Text,
                initial: Value::Text(String::new()),
            },
            SessionFieldDef {
                name: "flag".into(),
                ty: Type::Bool,
                initial: Value::Bool(false),
            },
            SessionFieldDef {
                name: "slider_val".into(),
                ty: Type::Float,
                initial: Value::Float(50.0),
            },
            SessionFieldDef {
                name: "mode".into(),
                ty: Type::Enum {
                    name: "AuditMode".into(),
                },
                initial: Value::Enum {
                    variant: 0,
                    fields: Vec::new(),
                },
            },
            SessionFieldDef {
                name: "tab".into(),
                ty: Type::Enum {
                    name: "AuditTab".into(),
                },
                initial: Value::Enum {
                    variant: 0,
                    fields: Vec::new(),
                },
            },
            SessionFieldDef {
                name: "selected_keys".into(),
                ty: Type::list(Type::Text),
                initial: Value::List(Vec::new()),
            },
            SessionFieldDef {
                name: "search".into(),
                ty: Type::Text,
                initial: Value::Text(String::new()),
            },
            SessionFieldDef {
                name: "modal_open".into(),
                ty: Type::Bool,
                initial: Value::Bool(false),
            },
            SessionFieldDef {
                name: "quantity".into(),
                ty: Type::Float,
                initial: Value::Float(1.0),
            },
        ],
    }]
}

fn localized(key: impl Into<String>, en: &str) -> LocalizedText {
    let mut lt = LocalizedText::new([("en", en)]);
    lt.key = key.into();
    lt
}

fn make_el(kind: &str, path: &str, source: SourceLocation) -> Element {
    Element {
        kind: kind.into(),
        id: None,
        path: path.into(),
        props: BTreeMap::new(),
        template: None,
        children: Vec::new(),
        action: None,
        source,
        skeleton: None,
    }
}

pub(crate) fn make_temp_dir(prefix: &str) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("{prefix}-{pid}-{seq}"));
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Ensure a directory exists, creating parents as needed.
#[allow(dead_code)]
pub(crate) fn ensure_dir(path: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(path)
}
