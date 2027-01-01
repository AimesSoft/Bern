//! The views of components and windows, with a window's close check.

use super::values::{session_class, session_var, swift_type};
use super::{Ctx, Generator, Out, OutlineState, Platform};
use crate::names::{self, double, label, member, string};
use bern_ir::{Action, ComponentDef, Expr, Node, ParamKind, WindowDef, WindowRole};

impl Generator<'_> {
    fn uses_engine(&self, nodes: &[&Node]) -> bool {
        let mut uses = false;
        for node in nodes {
            node.walk(&mut |node| match node {
                Node::Element(element) if matches!(element.action, Some(Action::Engine { .. })) => {
                    uses = true;
                }
                // A slot an optional module fills shows while the module
                // runs, which the engine's state says.
                Node::If(node) => {
                    for (condition, _) in &node.branches {
                        condition.walk(&mut |part| {
                            uses |= matches!(
                                part.kind,
                                bern_ir::ExprKind::Binding {
                                    binding: bern_ir::Binding::Engine { .. }
                                }
                            );
                        });
                    }
                }
                _ => {}
            });
        }
        uses
    }

    pub(super) fn component(&self, out: &mut Out, component: &ComponentDef) {
        let name = names::component(&component.name);
        out.line(format!(
            "/// Generated from the `{}` component.",
            component.name
        ));
        // A toolbar is not an independent view. Its modifier attaches both
        // native items and searchable/palette behavior to the owning view.
        let toolbar = self.is_toolbar(&component.body);
        let kind = if toolbar { "ViewModifier" } else { "View" };
        out.open(format!("struct {name}: {kind} {{"));
        let mut sessions = Vec::new();
        let mut client = false;
        let mut header_lines = Vec::new();
        let mut call_args = Vec::new();
        for param in &component.params {
            match &param.kind {
                ParamKind::Value { ty } => {
                    let decl = format!("let {}: {}", member(&param.name), swift_type(ty));
                    out.line(&decl);
                    header_lines.push(decl);
                    call_args.push(format!("{}: {}", label(&param.name), member(&param.name)));
                }
                ParamKind::Client { .. } => client = true,
                ParamKind::Session { session } => {
                    if !sessions.contains(session) {
                        sessions.push(session.clone());
                    }
                }
                ParamKind::Windows | ParamKind::Players => {}
            }
        }
        let query_root = self.app.has_query_presentation_root(&component.body);
        if query_root {
            out.line("var __bernCellCorner: CGFloat? = nil");
        }
        if client || self.uses_engine(&[&component.body]) {
            let line = "@Environment(BernEngine.self) private var bernEngine".to_string();
            out.line(&line);
            header_lines.push(line);
        }
        for session in &sessions {
            let line = format!(
                "@Environment({}.self) private var {}",
                session_class(session),
                session_var(session)
            );
            out.line(&line);
            header_lines.push(line);
        }
        for line in [
            "@Environment(BernWindowContext.self) private var bernWindow",
            "@Environment(\\.bernInert) private var bernInert",
        ] {
            out.line(line);
            header_lines.push(line.to_string());
        }
        if Self::uses_toolbar(&component.body) {
            let line = "@Environment(\\.colorScheme) private var bernColorScheme".to_string();
            out.line(&line);
            header_lines.push(line);
        }
        if Self::uses_toolbar_control_group(&component.body) {
            let line = "@Environment(\\.bernAccent) private var bernAccent".to_string();
            out.line(&line);
            header_lines.push(line);
        }
        out.line("");
        out.open(if toolbar {
            "func body(content bernContent: Content) -> some View {"
        } else {
            "var body: some View {"
        });
        let outline_active =
            !toolbar && Self::node_weight(&component.body) >= Self::OUTLINE_COMPONENT_THRESHOLD;
        if outline_active {
            *self.outliner.borrow_mut() = Some(OutlineState {
                owner: name.clone(),
                header_lines,
                call_args: call_args.join(", "),
                next_id: 0,
                emitted: Vec::new(),
            });
        }
        let ctx = Ctx {
            component: component.name.clone(),
            accordion_corner: query_root.then(|| "__bernCellCorner".into()),
            in_outline_root: outline_active,
            ..Ctx::default()
        };
        if toolbar {
            out.line("bernContent");
            self.toolbar(out, std::slice::from_ref(&component.body), &ctx);
        } else {
            self.node(out, &component.body, &ctx);
        }
        out.close("}");
        out.close("}");
        out.line("");
        if let Some(state) = self.outliner.borrow_mut().take() {
            for snippet in state.emitted {
                for line in snippet.lines() {
                    out.line(line);
                }
            }
        }
    }

    /// Whether `window` is the `StatusItem(panel:)` window.
    pub(super) fn is_status_panel(&self, window: &WindowDef) -> bool {
        self.app
            .windows
            .status_item
            .as_ref()
            .and_then(|item| item.window_id("panel"))
            == Some(window.id.as_str())
    }

    /// Whether `window` is hosted on macOS by a standalone `BernFloatingPanelController`
    /// (`NSPanel` + `NSHostingView`, or `NSPopover` for `StatusItem(panel:)`)
    /// instead of a single `SwiftUI.Window` scene.
    pub(super) fn is_floating_panel(&self, window: &WindowDef) -> bool {
        let is_status_panel = self.is_status_panel(window);
        self.platform == Platform::Macos
            && window.id != self.app.windows.primary
            && window.attach_to.is_none()
            && window.role != WindowRole::Settings
            && window.role != WindowRole::Dialog
            && (window.no_activate || window.multi || is_status_panel)
    }

    pub(super) fn window(&self, out: &mut Out, index: usize, window: &WindowDef) {
        let is_attached = window.attach_to.is_some();
        let is_floating_panel = self.is_floating_panel(window);
        let has_drag_area = self.app.window_has_drag_area(&window.id);
        out.line(format!("/// Root of the `{}` window.", window.id));
        out.open(format!("struct BernWindow{index}: View {{"));
        let sessions: Vec<String> = window
            .sessions
            .iter()
            .map(|session| format!("{}()", session_class(session)))
            .collect();
        if (is_attached || is_floating_panel) && self.platform == Platform::Macos {
            out.line("let context: BernWindowContext");
        } else if window.multi {
            let attached_arg = if is_attached {
                ", isAttached: true"
            } else {
                ""
            };
            out.line("@State private var context: BernWindowContext");
            out.line("");
            out.open("init(key: String = \"\") {");
            out.line(format!(
                "_context = State(initialValue: BernWindowContext(kind: {index}, kindID: {}, key: key, isSettings: {}{attached_arg}, sessions: [{}]))",
                string(&window.id),
                window.role == WindowRole::Settings,
                sessions.join(", ")
            ));
            out.close("}");
        } else {
            let attached_arg = if is_attached {
                ", isAttached: true"
            } else {
                ""
            };
            out.line(format!(
                "@State private var context = BernWindowContext(kind: {index}, kindID: {}, isSettings: {}{attached_arg}, sessions: [{}])",
                string(&window.id),
                window.role == WindowRole::Settings,
                sessions.join(", ")
            ));
        }
        out.line("@Environment(BernEngine.self) private var bernEngine");
        out.line("@Environment(\\.bernInert) private var bernInert");
        if Self::uses_toolbar(&window.content) {
            out.line("@Environment(\\.colorScheme) private var bernColorScheme");
        }
        if Self::uses_toolbar_control_group(&window.content) {
            out.line("@Environment(\\.bernAccent) private var bernAccent");
        }
        // Content written inline in the window sees the same names as a
        // component body: the window and its sessions.
        out.line("private var bernWindow: BernWindowContext { context }");
        for session in &window.sessions {
            out.line(format!(
                "private var {}: {} {{ context.session({}.self) }}",
                session_var(session),
                session_class(session),
                session_class(session)
            ));
        }
        out.line("");
        out.open("var body: some View {");
        out.open("BernWindowRoot(context: context) {");
        let ctx = Ctx {
            component: window.id.clone(),
            window: true,
            ..Ctx::default()
        };
        // A macOS settings window takes its content's height.
        if self.platform == Platform::Macos && window.role == WindowRole::Settings {
            out.open("BernSearchPaletteHost(fits: true) {");
        } else {
            out.open("BernSearchPaletteHost {");
        }
        self.node(out, &window.content, &ctx);
        out.close("}");
        out.close("}");
        let needs_behavior = !is_attached
            && !is_floating_panel
            && (window.chrome != bern_ir::WindowChrome::Standard
                || window.immersive.is_some()
                || window.idle_after.is_some()
                || window.landscape.is_some()
                || window.keep_screen_on.is_some()
                || window.max_width.is_some()
                || window.max_height.is_some()
                || window.resizable != bern_ir::WindowResizable::Both
                || window.dynamic_height.is_some()
                || window.always_on_top.is_some()
                || window.hide_on_deactivate.is_some()
                || window.snap_to_edges.is_some()
                || window.skip_taskbar
                || window.backdrop.is_some()
                || window.appearance.is_some()
                || window.persist_frame
                || window.hover_leave_delay.is_some()
                || has_drag_area);
        if is_floating_panel {
            let mut args = vec!["context: context".to_string()];
            if self.is_status_panel(window) {
                args.push("isStatusPanel: true".into());
            }
            if window.chrome == bern_ir::WindowChrome::Borderless {
                args.push("borderless: true".into());
            }
            if let Some(expr) = &window.always_on_top {
                args.push(format!("alwaysOnTop: {}", self.expr(expr)));
            }
            if let Some(expr) = &window.hide_on_deactivate {
                args.push(format!("hideOnDeactivate: {}", self.expr(expr)));
            }
            if let Some(expr) = &window.snap_to_edges {
                args.push(format!("snapToEdges: {}", self.expr(expr)));
            }
            if let Some(expr) = &window.backdrop {
                args.push(format!("backdrop: {}", self.expr(expr)));
            }
            if let Some(expr) = &window.appearance {
                args.push(format!("appearance: {}", self.expr(expr)));
            }
            if let Some(expr) = &window.dynamic_height {
                args.push(format!("dynamicHeight: Double({})", self.expr(expr)));
            }
            if let Some(delay) = window.hover_leave_delay {
                args.push(format!("hoverLeaveDelay: {}", double(delay)));
            }
            if has_drag_area {
                args.push("hasDragArea: true".into());
            }
            out.line(format!(
                ".modifier(BernFloatingPanelBehavior({}))",
                args.join(", ")
            ));
        } else if needs_behavior {
            let mut args = vec![
                "context: context".to_string(),
                format!(
                    "unified: {}",
                    window.chrome == bern_ir::WindowChrome::Unified
                ),
            ];
            if window.chrome == bern_ir::WindowChrome::Borderless {
                args.push("borderless: true".into());
            }
            args.push(format!(
                "idleAfter: {}",
                window
                    .idle_after
                    .map(double)
                    .unwrap_or_else(|| "nil".into())
            ));
            args.push(format!(
                "immersive: {}",
                window
                    .immersive
                    .as_ref()
                    .map(|expr| self.expr(expr))
                    .unwrap_or_else(|| "false".into())
            ));
            args.push(format!(
                "idleEnabled: {}",
                window
                    .idle_enabled
                    .as_ref()
                    .map(|e| self.expr(e))
                    .unwrap_or_else(|| "true".into())
            ));
            args.push(format!(
                "landscape: {}",
                window
                    .landscape
                    .as_ref()
                    .map(|e| self.expr(e))
                    .unwrap_or_else(|| "nil".into())
            ));
            if let Some(expr) = &window.keep_screen_on {
                args.push(format!("keepScreenOn: {}", self.expr(expr)));
            }
            if let Some(v) = window.min_width {
                args.push(format!("minWidth: {}", double(v)));
            }
            if let Some(v) = window.min_height {
                args.push(format!("minHeight: {}", double(v)));
            }
            if let Some(v) = window.max_width {
                args.push(format!("maxWidth: {}", double(v)));
            }
            if let Some(v) = window.max_height {
                args.push(format!("maxHeight: {}", double(v)));
            }
            if window.resizable != bern_ir::WindowResizable::Both {
                let mode = match window.resizable {
                    bern_ir::WindowResizable::Both => ".both",
                    bern_ir::WindowResizable::Horizontal => ".horizontal",
                    bern_ir::WindowResizable::Vertical => ".vertical",
                    bern_ir::WindowResizable::None => ".none",
                };
                args.push(format!("resizable: {mode}"));
            }
            if let Some(expr) = &window.dynamic_height {
                args.push(format!("dynamicHeight: Double({})", self.expr(expr)));
            }
            if let Some(expr) = &window.always_on_top {
                args.push(format!("alwaysOnTop: {}", self.expr(expr)));
            }
            if let Some(expr) = &window.hide_on_deactivate {
                args.push(format!("hideOnDeactivate: {}", self.expr(expr)));
            }
            if let Some(expr) = &window.snap_to_edges {
                args.push(format!("snapToEdges: {}", self.expr(expr)));
            }
            if window.role == WindowRole::Utility {
                args.push("isUtility: true".into());
            }
            if has_drag_area {
                args.push("hasDragArea: true".into());
            }
            if window.skip_taskbar {
                args.push("skipTaskbar: true".into());
            }
            if let Some(expr) = &window.backdrop {
                args.push(format!("backdrop: {}", self.expr(expr)));
            }
            if let Some(expr) = &window.appearance {
                args.push(format!("appearance: {}", self.expr(expr)));
            }
            if window.persist_frame {
                args.push("persistFrame: true".into());
            }
            if let Some(delay) = window.hover_leave_delay {
                args.push(format!("hoverLeaveDelay: {}", double(delay)));
            }
            out.line(format!(
                ".modifier(BernWindowBehavior({}))",
                args.join(", ")
            ));
        }
        // Attached floating strip windows hosted by this macOS window.
        if self.platform == Platform::Macos && !is_attached {
            let attached_children: Vec<usize> = self
                .app
                .windows
                .windows
                .iter()
                .enumerate()
                .filter(|(_, child)| child.attach_to.as_deref() == Some(window.id.as_str()))
                .map(|(child_index, _)| child_index)
                .collect();
            if !attached_children.is_empty() {
                out.open(".background {");
                out.open("SwiftUI.ZStack {");
                for child_index in attached_children {
                    out.line(format!(
                        "BernAttachedHost{child_index}(hostContext: context)"
                    ));
                }
                out.close("}");
                out.close("}");
            }
        }
        // The application's accent and appearance, chosen at run time, or
        // the accent of its brand.
        let catalog = &self.app.windows;
        let brand = bern_target_api::style::brand_accent(self.app);
        if catalog.accent.is_some()
            || catalog.appearance.is_some()
            || catalog.palette.is_some()
            || catalog.font_family.is_some()
            || brand.is_some()
        {
            let font_family_arg = catalog
                .font_family
                .as_ref()
                .map(|expr| format!(", fontFamily: {}", self.expr(expr)))
                .unwrap_or_default();
            out.line(format!(
                ".modifier(BernThemeChoice(accent: {}, appearance: {}, palette: {}{font_family_arg}))",
                catalog
                    .accent
                    .as_ref()
                    .map(|expr| format!("BernAccents.color(({}).bernName)", self.expr(expr)))
                    .or_else(
                        || brand.map(|color| format!("BernColor{}", crate::style::color(&color)))
                    )
                    .unwrap_or_else(|| "nil".into()),
                catalog
                    .appearance
                    .as_ref()
                    .map(|expr| format!("({}).bernName", self.expr(expr)))
                    .unwrap_or_else(|| "nil".into()),
                catalog
                    .palette
                    .as_ref()
                    .map(|expr| self.expr(expr))
                    .unwrap_or_else(|| "\"\"".into())
            ));
        }
        // The application icon, chosen at run time: the variant's alternate
        // icon by its asset name, `nil` for `Default`.
        if let Some(icon) = &catalog.icon {
            let names: Vec<String> = bern_target_api::icon::choices(self.app)
                .into_iter()
                .filter_map(|(variant, alternate)| {
                    Some(format!(
                        "{}: {}",
                        string(&variant),
                        string(&crate::alternate_icon(&alternate?))
                    ))
                })
                .collect();
            if !names.is_empty() {
                out.line(format!(
                    ".modifier(BernIconChoice(icon: ([{}] as [String: String])[({}).bernName]))",
                    names.join(", "),
                    self.expr(icon)
                ));
            }
        }
        for session in &window.sessions {
            out.line(format!(
                ".environment(context.session({}.self))",
                session_class(session)
            ));
        }
        let frame: Vec<String> = [
            window.min_width.map(|v| format!("minWidth: {}", double(v))),
            if window.dynamic_height.is_some() {
                None
            } else {
                window
                    .min_height
                    .map(|v| format!("minHeight: {}", double(v)))
            },
        ]
        .into_iter()
        .flatten()
        .collect();
        match self.platform {
            _ if is_attached || is_floating_panel => {}
            Platform::Macos if window.role == WindowRole::Settings => {
                if let Some(width) = window.width {
                    out.line(format!(".frame(width: {})", double(width)));
                }
                // macOS settings windows fit their content and resize per tab.
                out.line(".scrollDisabled(true)");
                out.line(".fixedSize(horizontal: false, vertical: true)");
            }
            Platform::Macos if !frame.is_empty() => {
                out.line(format!(".frame({})", frame.join(", ")));
            }
            // The minimum size applies where people resize windows (iPad);
            // iPhone screens and sheets size them.
            Platform::Ios
                if window.role != WindowRole::Settings
                    && (window.min_width.is_some() || window.min_height.is_some()) =>
            {
                let side = |value: Option<f64>| value.map(double).unwrap_or_else(|| "nil".into());
                out.line(format!(
                    ".bernMinimumSize(width: {}, height: {})",
                    side(window.min_width),
                    side(window.min_height)
                ));
            }
            _ => {}
        }
        if window.close.is_some() {
            out.line(".onAppear { context.closeCheck = bernCloseCheck() }");
        }
        out.close("}");
        if let Some(close) = &window.close {
            self.close_check(out, close);
        }
        out.close("}");
        out.line("");

        if is_attached && self.platform == Platform::Macos {
            self.attached_host(out, index, window, &sessions);
        }
    }

    fn attached_host(&self, out: &mut Out, index: usize, window: &WindowDef, sessions: &[String]) {
        let edge = match window.attach_edge {
            Some(bern_ir::AttachEdge::Bottom) => ".bottom",
            _ => ".top",
        };
        let explicit_height = window
            .dynamic_height
            .as_ref()
            .map(|expr| format!("Double({})", self.expr(expr)))
            .or_else(|| window.height.map(double))
            .unwrap_or_else(|| "nil".into());
        let min_height = window
            .min_height
            .map(double)
            .unwrap_or_else(|| "nil".into());
        let shown = window
            .shown
            .as_ref()
            .map(|expr| self.expr(expr))
            .unwrap_or_else(|| "true".into());
        let backdrop = window
            .backdrop
            .as_ref()
            .map(|expr| self.expr(expr))
            .unwrap_or_else(|| "nil".into());
        let appearance = window
            .appearance
            .as_ref()
            .map(|expr| self.expr(expr))
            .unwrap_or_else(|| "nil".into());
        out.line(format!(
            "/// Hosts the attached `{}` strip panel on its parent window.",
            window.id
        ));
        out.open(format!("struct BernAttachedHost{index}: View {{"));
        out.line("let hostContext: BernWindowContext");
        out.line(format!(
            "@State private var context = BernWindowContext(kind: {index}, kindID: {}, isSettings: false, isAttached: true, sessions: [{}])",
            string(&window.id),
            sessions.join(", ")
        ));
        out.line("@Environment(BernEngine.self) private var bernEngine");
        out.line("private var bernWindow: BernWindowContext { hostContext }");
        for session in &window.sessions {
            out.line(format!(
                "private var {}: {} {{ context.session({}.self) }}",
                session_var(session),
                session_class(session),
                session_class(session)
            ));
        }
        out.line("");
        out.open("var body: some View {");
        out.open(format!(
            "BernAttachedPanelBridge(hostContext: hostContext, attachedContext: context, edge: {edge}, gap: {}, inset: {}, explicitHeight: {explicit_height}, minHeight: {min_height}, passThrough: {}, noActivate: {}, shown: {shown}, backdrop: {backdrop}, appearance: {appearance}) {{",
            double(window.attach_gap),
            double(window.attach_inset),
            window.pass_through,
            window.no_activate,
        ));
        out.line(format!("BernWindow{index}(context: context)"));
        out.line("    .environment(BernEngine.shared)");
        out.close("}");
        out.line(".frame(width: 0, height: 0)");
        out.line(".allowsHitTesting(false)");
        out.line(".accessibilityHidden(true)");
        out.close("}");
        out.close("}");
        out.line("");
    }

    /// Lines that bind the sessions and engine an expression reads.
    fn locals(&self, out: &mut Out, exprs: &[&Expr]) {
        let mut sessions = Vec::new();
        for expr in exprs {
            for session in expr.sessions() {
                if !sessions.contains(&session) {
                    sessions.push(session);
                }
            }
        }
        for session in sessions {
            out.line(format!(
                "let {} = context.session({}.self)",
                session_var(&session),
                session_class(&session)
            ));
        }
    }

    /// The window's close check: evaluated against its own drafts when
    /// closing is requested, with the declared save command.
    fn close_check(&self, out: &mut Out, close: &bern_ir::CloseCheck) {
        let engine = close.exprs().iter().any(|expr| expr.reads_engine())
            || matches!(close.save, Some(Action::Engine { .. }));
        out.line("");
        out.open("private func bernCloseCheck() -> BernCloseCheck {");
        out.line("let context = self.context");
        if engine {
            out.line("let bernEngine = self.bernEngine");
        }
        out.open("return BernCloseCheck(");
        out.open("needsConfirmation: {");
        self.locals(out, &[&close.when]);
        out.line(format!("return {}", self.expr(&close.when)));
        out.close("},");
        out.open("message: {");
        self.locals(out, &close.message.exprs());
        out.line(format!("return {}", self.text(&close.message)));
        out.close("},");
        match &close.save {
            Some(Action::Engine { command, args }) => {
                let spec = &self.app.protocol.commands[*command];
                out.open("save: { done in");
                self.locals(out, &args.iter().collect::<Vec<_>>());
                let mut values: Vec<_> = args.iter().map(|arg| self.expr(arg)).collect();
                values.push("from: context".into());
                values.push("completion: done".into());
                out.line(format!(
                    "bernEngine.{}({})",
                    member(&self.app.protocol.command_symbol(spec)),
                    values.join(", ")
                ));
                out.close("}");
            }
            _ => out.line("save: nil"),
        }
        out.close(")");
        out.close("}");
    }
}
