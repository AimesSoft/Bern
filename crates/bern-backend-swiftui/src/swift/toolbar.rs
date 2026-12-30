//! Toolbars, side panels, menus and search.

use super::{Ctx, Generator, Out, Platform, case_pattern};
use crate::names::{case, double, member, string};
use bern_ir::{Element, IfNode, Node, Prop};

impl Generator<'_> {
    /// A toolbar remains a container attachment across component aliases. Do
    /// not descend into view containers: their toolbars belong to them.
    pub(super) fn is_toolbar(&self, node: &Node) -> bool {
        let mut node = node;
        // Cycles are rejected by the compiler; keep malformed IR bounded too.
        for _ in 0..=self.app.components.len() {
            match node {
                Node::Element(element) => return element.kind == "Toolbar",
                Node::Component(reference) => {
                    let Some(component) = self.app.component(&reference.component) else {
                        return false;
                    };
                    node = &component.body;
                }
                _ => return false,
            }
        }
        false
    }

    /// Whether `node` is a `Toolbar` attachment (direct, via component alias,
    /// or inside control flow without entering a nested view container).
    pub(super) fn contains_conditional_toolbar(&self, node: &Node) -> bool {
        match node {
            Node::Element(element) => element.kind == "Toolbar",
            Node::Component(_) => self.is_toolbar(node),
            Node::If(branch) => branch
                .branches
                .iter()
                .flat_map(|(_, body)| body.iter())
                .chain(branch.otherwise.iter())
                .any(|child| self.contains_conditional_toolbar(child)),
            Node::IfLet(branch) => branch
                .then
                .iter()
                .chain(branch.otherwise.iter())
                .any(|child| self.contains_conditional_toolbar(child)),
            Node::Match(branch) => branch
                .arms
                .iter()
                .flat_map(|arm| arm.body.iter())
                .any(|child| self.contains_conditional_toolbar(child)),
        }
    }

    /// Whether `node` produces only toolbar attachments and no visible views
    /// of its own, so the enclosing container's body can skip emitting an
    /// empty conditional shell.
    pub(super) fn is_toolbar_only(&self, node: &Node) -> bool {
        match node {
            Node::Element(element) => element.kind == "Toolbar",
            Node::Component(_) => self.is_toolbar(node),
            Node::If(branch) => {
                self.contains_conditional_toolbar(node)
                    && branch
                        .branches
                        .iter()
                        .flat_map(|(_, body)| body.iter())
                        .chain(branch.otherwise.iter())
                        .all(|child| self.is_toolbar_only(child))
            }
            Node::IfLet(branch) => {
                self.contains_conditional_toolbar(node)
                    && branch
                        .then
                        .iter()
                        .chain(branch.otherwise.iter())
                        .all(|child| self.is_toolbar_only(child))
            }
            Node::Match(branch) => {
                self.contains_conditional_toolbar(node)
                    && branch
                        .arms
                        .iter()
                        .flat_map(|arm| arm.body.iter())
                        .all(|child| self.is_toolbar_only(child))
            }
        }
    }

    fn conditional_toolbar_branch(&self, out: &mut Out, nodes: &[Node], ctx: &Ctx) {
        if nodes
            .iter()
            .any(|child| self.contains_conditional_toolbar(child))
        {
            out.line("SwiftUI.Color.clear");
            self.toolbar(out, nodes, ctx);
        } else {
            out.line("SwiftUI.EmptyView()");
        }
    }

    fn conditional_toolbar_node(&self, out: &mut Out, node: &Node, ctx: &Ctx) {
        match node {
            Node::If(branch) => {
                for (index, (condition, body)) in branch.branches.iter().enumerate() {
                    let keyword = if index == 0 { "if" } else { "} else if" };
                    if index == 0 {
                        out.open(format!("{keyword} {} {{", self.expr(condition)));
                    } else {
                        out.indent -= 1;
                        out.open(format!("{keyword} {} {{", self.expr(condition)));
                    }
                    self.conditional_toolbar_branch(out, body, ctx);
                }
                if !branch.otherwise.is_empty() {
                    out.indent -= 1;
                    out.open("} else {");
                    self.conditional_toolbar_branch(out, &branch.otherwise, ctx);
                }
                out.close("}");
            }
            Node::IfLet(branch) => {
                out.open(format!(
                    "if let {} = {} {{",
                    member(&branch.var),
                    self.expr(&branch.value)
                ));
                self.conditional_toolbar_branch(out, &branch.then, ctx);
                if !branch.otherwise.is_empty() {
                    out.indent -= 1;
                    out.open("} else {");
                    self.conditional_toolbar_branch(out, &branch.otherwise, ctx);
                }
                out.close("}");
            }
            Node::Match(branch) => {
                let def = self.types().enum_def(&branch.enum_name).expect("enum");
                out.open(format!("switch {} {{", self.expr(&branch.value)));
                for arm in &branch.arms {
                    out.open(format!("{}:", case_pattern(def, arm)));
                    self.conditional_toolbar_branch(out, &arm.body, ctx);
                    out.indent -= 1;
                }
                out.close("}");
            }
            _ => {}
        }
    }

    pub(super) fn toolbar(&self, out: &mut Out, children: &[Node], ctx: &Ctx) {
        for child in children {
            match child {
                Node::Component(reference) if self.is_toolbar(child) => {
                    out.line(format!(".modifier({})", self.component_call(reference)));
                }
                Node::If(_) | Node::IfLet(_) | Node::Match(_)
                    if self.contains_conditional_toolbar(child) =>
                {
                    out.open(".background {");
                    self.conditional_toolbar_node(out, child, ctx);
                    out.close("}");
                }
                _ => {}
            }
        }
        let has_palette = children.iter().any(|n| {
            matches!(
                n,
                Node::Element(e)
                    if e.kind == "Toolbar"
                        && e.children.iter().any(|n| {
                            matches!(
                                n,
                                Node::Element(e)
                                    if e.kind == "Search" && e.keyword("style") == Some("palette")
                            )
                        })
            )
        });
        let toolbars: Vec<&Element> = children
            .iter()
            .filter_map(|node| match node {
                Node::Element(element) if element.kind == "Toolbar" => Some(element),
                _ => None,
            })
            .collect();
        let is_search = |node: &Node| matches!(node, Node::Element(item) if item.kind == "Search" && item.keyword("style") != Some("palette"));
        let items: Vec<&Element> = toolbars
            .iter()
            .copied()
            .filter(|toolbar| toolbar.children.iter().any(|node| !is_search(node)))
            .collect();
        let has_toolbar_search = self.platform == Platform::Macos
            && toolbars
                .iter()
                .any(|toolbar| toolbar.children.iter().any(is_search));
        let has_active_toolbar = !items.is_empty() || has_toolbar_search;
        // A view kept mounted under a covering layer (`bernInert`) yields the
        // window's toolbar and palette frame without unmounting its own body.
        if has_palette || has_active_toolbar {
            out.open(".background {");
            out.open("BernActiveToolbarGate {");
            out.open("if !bernInert {");
            out.line("SwiftUI.Color.clear");
            if has_palette {
                out.line(".modifier(BernPaletteDetail())");
            }
            if !items.is_empty() {
                out.open(".toolbar {");
                for toolbar in items {
                    let children: Vec<Node> = toolbar
                        .children
                        .iter()
                        .filter(|node| !is_search(node))
                        .cloned()
                        .collect();
                    self.toolbar_items(out, &children, ctx);
                }
                out.close("}");
            }
            if has_active_toolbar {
                out.line(".preference(key: BernHasActiveToolbar.self, value: true)");
            }
            out.close("}");
            out.close("}");
            out.close("}");
        }
        for toolbar in toolbars {
            for node in &toolbar.children {
                if let Node::Element(search) = node
                    && search.kind == "Search"
                    && search.keyword("style") != Some("palette")
                {
                    let placement = match self.platform {
                        Platform::Macos => ".toolbar",
                        Platform::Ios | Platform::Tvos | Platform::Watchos => ".automatic",
                    };
                    self.searchable(out, search, placement, ctx);
                }
            }
        }
    }

    /// The side panel standing in `children`, at the trailing edge of the
    /// container they belong to.
    pub(super) fn inspector(&self, out: &mut Out, children: &[Node], ctx: &Ctx) {
        let Some(panel) = children.iter().find_map(|node| match node {
            Node::Element(child) if child.kind == "Inspector" => Some(child),
            _ => None,
        }) else {
            return;
        };
        let presented = self.field(panel, "presented").expect("bool field");
        if self.platform == Platform::Watchos {
            out.open(format!(
                ".sheet(isPresented: {}) {{",
                self.binding_of(&presented)
            ));
            out.open("SwiftUI.ScrollView {");
            out.open("SwiftUI.VStack(alignment: .leading, spacing: 10) {");
            self.nodes(out, &panel.children, ctx);
            out.close("}");
            out.line(".frame(maxWidth: .infinity, alignment: .topLeading)");
            out.close("}");
            out.close("}");
            return;
        }
        out.open(format!(
            ".inspector(isPresented: {}) {{",
            self.binding_of(&presented)
        ));
        out.open("SwiftUI.VStack(alignment: .leading, spacing: 12) {");
        self.nodes(out, &panel.children, ctx);
        out.close("}");
        out.line(".padding(16)");
        out.line(".frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)");
        if let Some(width) = panel.number("width") {
            out.line(format!(
                ".inspectorColumnWidth(min: {}, ideal: {}, max: {})",
                double(width * 0.8),
                double(width),
                double(width * 1.5)
            ));
        }
        out.close("}");
    }

    /// A search field at `placement`, with its results below it.
    pub(super) fn searchable(&self, out: &mut Out, search: &Element, placement: &str, ctx: &Ctx) {
        let field = self.field(search, "value").expect("search field");
        let prompt = self
            .text_prop(search, "prompt")
            .unwrap_or_else(|| "nil".into());
        let submit = search
            .action
            .as_ref()
            .map(|action| format!(", submit: {{ {} }}", self.action(action)))
            .unwrap_or_default();
        let shortcut = self
            .shortcut(search)
            .map(|shortcut| format!(", shortcut: {shortcut}"))
            .unwrap_or_default();
        // A search with results shows them in place of what it searches on
        // iOS; one without filters its page as it is.
        let results = if search.children.is_empty() {
            ""
        } else {
            ", hasResults: true"
        };
        let auto_focus = if search.keyword("auto_focus") == Some("true") {
            ", autoFocus: true"
        } else {
            ""
        };
        out.open(format!(
            ".modifier(BernSearchable(text: {}, placement: {placement}, prompt: {prompt}, target: {}{submit}{shortcut}{results}{auto_focus}) {{",
            self.binding_of(&field),
            self.target(search, ctx)
        ));
        if search.children.is_empty() {
            out.line("SwiftUI.EmptyView()");
        } else {
            self.nodes(out, &search.children, ctx);
        }
        out.close("})");
    }

    /// The items of one toolbar. Items before a `Spacer` stand at the
    /// leading end, where the way back is; the rest at the trailing end.
    /// Items between `Divider`s form one group on a shared background,
    /// and a fixed space parts the groups, as the platform's toolbars group
    /// their sections; a picker stands in the center.
    fn toolbar_items(&self, out: &mut Out, children: &[Node], ctx: &Ctx) {
        let split = children
            .iter()
            .position(|node| matches!(node, Node::Element(element) if element.kind == "Spacer"));
        let (leading, trailing) = match split {
            Some(index) => (&children[..index], &children[index + 1..]),
            None => (&children[..0], children),
        };
        if !leading.is_empty() {
            self.toolbar_groups(out, leading, ".navigation", ctx);
        }
        // The trailing end: on macOS `.primaryAction` is the leading one,
        // and without a title the items follow the window's buttons unless
        // a flexible space stands before them.
        let placement = match self.platform {
            Platform::Macos => {
                out.open("if #available(macOS 26.0, *) {");
                out.line("SwiftUI.ToolbarSpacer(.flexible, placement: .automatic)");
                out.close("}");
                ".automatic"
            }
            Platform::Ios | Platform::Tvos | Platform::Watchos => ".primaryAction",
        };
        self.toolbar_groups(out, trailing, placement, ctx);
    }

    /// Whether `root` contains any `Toolbar` element, which needs the
    /// surrounding `colorScheme` forwarded into its `ToolbarItem` /
    /// `ToolbarItemGroup` content so toolbar popovers and controls inherit
    /// local `appearance: dark` / `light` scopes.
    pub(super) fn uses_toolbar(root: &Node) -> bool {
        let mut found = false;
        root.walk(&mut |node| {
            if let Node::Element(toolbar) = node
                && toolbar.kind == "Toolbar"
            {
                found = true;
            }
        });
        found
    }

    /// Whether `root` contains a `Toolbar` with a `ControlGroup` item (direct
    /// or inside a toolbar conditional), which needs the surrounding
    /// appearance and accent forwarded into its `ToolbarItem`.
    pub(super) fn uses_toolbar_control_group(root: &Node) -> bool {
        let mut found = false;
        root.walk(&mut |node| {
            if let Node::Element(toolbar) = node
                && toolbar.kind == "Toolbar"
                && contains_toolbar_control_group(&toolbar.children)
            {
                found = true;
            }
        });
        found
    }

    fn flush_toolbar_group(
        &self,
        out: &mut Out,
        group: &mut Vec<Node>,
        emitted_groups: &mut usize,
        placement: &str,
        ctx: &Ctx,
    ) {
        if group.is_empty() {
            return;
        }
        if *emitted_groups > 0 && self.platform != Platform::Watchos {
            out.open("if #available(macOS 26.0, iOS 26.0, tvOS 26.0, *) {");
            out.line(format!(
                "SwiftUI.ToolbarSpacer(.fixed, placement: {placement})"
            ));
            out.close("}");
        }
        out.open(format!(
            "SwiftUI.ToolbarItemGroup(placement: {placement}) {{"
        ));
        let group_ctx = Ctx {
            toolbar: true,
            shared: group.len() > 1,
            ..ctx.clone()
        };
        let wide_palette = group.iter().any(|node| {
            matches!(
                node,
                Node::Element(element)
                    if element.kind == "Search" && element.keyword("display") != Some("icon")
            )
        });
        let scheme_expr = match ctx.appearance.as_deref() {
            Some("dark") => ".dark",
            Some("light") => ".light",
            _ => "bernColorScheme",
        };
        if self.platform == Platform::Ios {
            // iOS draws a bar's buttons in the label color, as its own
            // way back is; the accent the window gives its controls
            // would color only these.
            out.open("SwiftUI.Group {");
            self.nodes(out, group, &group_ctx);
            out.close("}");
            out.line(".tint(nil as SwiftUI.Color?)");
            out.line(format!(".environment(\\.colorScheme, {scheme_expr})"));
        } else if self.platform == Platform::Macos && group.len() > 1 && !wide_palette {
            // Custom wrapper views and conditionals inside a toolbar group
            // split into separate circles unless joined by `ControlGroup`.
            out.open("SwiftUI.ControlGroup {");
            self.nodes(out, group, &group_ctx);
            out.close("}");
            out.line(format!(".environment(\\.colorScheme, {scheme_expr})"));
        } else {
            out.open("SwiftUI.Group {");
            self.nodes(out, group, &group_ctx);
            out.close("}");
            out.line(format!(".environment(\\.colorScheme, {scheme_expr})"));
        }
        out.close("}");
        group.clear();
        *emitted_groups += 1;
    }

    fn emit_toolbar_control_group(
        &self,
        out: &mut Out,
        element: &Element,
        placement: &str,
        ctx: &Ctx,
    ) {
        let group_ctx = Ctx {
            toolbar: false,
            shared: false,
            ..ctx.clone()
        };
        let scheme_expr = match ctx.appearance.as_deref() {
            Some("dark") => ".dark",
            Some("light") => ".light",
            _ => "bernColorScheme",
        };
        let emit_item = |out: &mut Out| {
            out.open(format!("SwiftUI.ToolbarItem(placement: {placement}) {{"));
            self.element(out, element, &group_ctx);
            self.motion_modifiers(out, element);
            out.line(format!(".environment(\\.colorScheme, {scheme_expr})"));
            out.line(".environment(\\.bernAccent, bernAccent)");
            out.line(".tint(bernAccent)");
            out.close("}");
        };
        if self.platform == Platform::Watchos {
            emit_item(out);
        } else {
            out.open("if #available(macOS 26.0, iOS 26.0, tvOS 26.0, *) {");
            emit_item(out);
            out.line(".sharedBackgroundVisibility(.hidden)");
            out.close("} else {");
            out.indent += 1;
            emit_item(out);
            out.close("}");
        }
    }

    fn toolbar_groups(&self, out: &mut Out, children: &[Node], placement: &str, ctx: &Ctx) {
        let mut current: Vec<Node> = Vec::new();
        let mut emitted_groups = 0usize;
        for node in children {
            match node {
                Node::Element(element) if element.kind == "Divider" => {
                    self.flush_toolbar_group(
                        out,
                        &mut current,
                        &mut emitted_groups,
                        placement,
                        ctx,
                    );
                }
                Node::Element(element) if element.kind == "Picker" => {
                    out.open("SwiftUI.ToolbarItem(placement: .principal) {");
                    self.element(out, element, ctx);
                    out.close("}");
                }
                // Words in a toolbar, such as the page a way back leads
                // to: an item of their own, without a background.
                Node::Element(element) if element.kind == "Text" => {
                    self.flush_toolbar_group(
                        out,
                        &mut current,
                        &mut emitted_groups,
                        placement,
                        ctx,
                    );
                    if self.platform == Platform::Watchos {
                        out.open(format!("SwiftUI.ToolbarItem(placement: {placement}) {{"));
                        self.element(out, element, ctx);
                        out.close("}");
                    } else {
                        out.open("if #available(macOS 26.0, iOS 26.0, tvOS 26.0, *) {");
                        out.open(format!("SwiftUI.ToolbarItem(placement: {placement}) {{"));
                        self.element(out, element, ctx);
                        out.close("}");
                        out.line(".sharedBackgroundVisibility(.hidden)");
                        out.close("} else {");
                        out.indent += 1;
                        out.open(format!("SwiftUI.ToolbarItem(placement: {placement}) {{"));
                        self.element(out, element, ctx);
                        out.close("}");
                        out.close("}");
                    }
                }
                // A `ControlGroup` draws its own shared glass capsule and
                // inherits the surrounding view's appearance and accent.
                Node::Element(element) if element.kind == "ControlGroup" => {
                    self.flush_toolbar_group(
                        out,
                        &mut current,
                        &mut emitted_groups,
                        placement,
                        ctx,
                    );
                    self.emit_toolbar_control_group(out, element, placement, ctx);
                }
                Node::If(if_node) if contains_toolbar_control_group_node(node) => {
                    self.flush_toolbar_group(
                        out,
                        &mut current,
                        &mut emitted_groups,
                        placement,
                        ctx,
                    );
                    for (index, (condition, body)) in if_node.branches.iter().enumerate() {
                        if index == 0 {
                            out.open(format!("if {} {{", self.expr(condition)));
                        } else {
                            out.indent -= 1;
                            out.open(format!("}} else if {} {{", self.expr(condition)));
                        }
                        if body.is_empty() {
                            out.line(format!(
                                "SwiftUI.ToolbarItemGroup(placement: {placement}) {{}}"
                            ));
                        } else {
                            self.toolbar_groups(out, body, placement, ctx);
                        }
                    }
                    if !if_node.otherwise.is_empty() {
                        out.indent -= 1;
                        out.open("} else {");
                        self.toolbar_groups(out, &if_node.otherwise, placement, ctx);
                    }
                    out.close("}");
                }
                node => current.push(node.clone()),
            }
        }
        self.flush_toolbar_group(out, &mut current, &mut emitted_groups, placement, ctx);
    }

    /// A menu of command items. The items are registered on the menu button,
    /// so external entries reach them whether the menu is open or not.
    pub(super) fn menu(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let label = self.text_prop(element, "label").unwrap_or_default();
        let hide_disabled = element.keyword("hide_disabled") == Some("true");
        if self.platform == Platform::Watchos {
            return self.watch_menu(out, element, hide_disabled, &label, ctx);
        }
        out.open("SwiftUI.Menu {");
        self.menu_walk(out, &element.children, &|out, item| {
            self.menu_leaf(out, item, hide_disabled);
        });
        out.close("} label: {");
        out.indent += 1;
        let icon_only = element.keyword("style") == Some("icon");
        let bold = element.keyword("bold") == Some("true");
        let has_icon = element.icon("icon").is_some();
        let diameter = self
            .length(element, "height")
            .filter(|_| icon_only && !ctx.toolbar);
        let capsule = element.keyword("shape") == Some("capsule") && !ctx.toolbar;
        // iOS draws no arrow on a menu's button; the capsule shows one, as
        // macOS's pull-down does.
        let arrow = capsule && self.platform.uikit();
        if arrow {
            // The design's pull-down (6.3): the symbol in a 16-point box, the
            // arrow in a 12-point one at 60 %, 6 apart, and the arrow's side
            // 11 points from the edge instead of 14.
            out.open("SwiftUI.HStack(spacing: 6) {");
        }
        let weight = if bold { ".fontWeight(.bold)" } else { "" };
        match element.icon("icon") {
            Some(icon) if arrow => {
                if Self::uses_custom_icon(icon) {
                    out.line(format!(
                        "BernIcon(name: {}, size: 16).frame(width: 16, height: 16).accessibilityHidden(true)",
                        string(icon)
                    ));
                } else {
                    out.line(format!(
                        "SwiftUI.Image(systemName: {}).frame(width: 16, height: 16).accessibilityHidden(true)",
                        string(icon)
                    ));
                }
                out.line(format!("SwiftUI.Text(verbatim: {label}){weight}"));
            }
            Some(icon) if Self::uses_custom_icon(icon) => {
                if icon_only {
                    let size = if diameter.is_some() { 18.0 } else { 16.0 };
                    out.line(format!(
                        "BernIcon(name: {}, size: {}).frame(width: {}, height: {}).accessibilityLabel(SwiftUI.Text(verbatim: {label}))",
                        string(icon),
                        double(size),
                        double(size),
                        double(size)
                    ));
                } else {
                    out.line(format!(
                        "BernIconLabel(title: {label}, icon: {}, bold: {bold})",
                        string(icon)
                    ));
                }
            }
            Some(icon) => {
                out.line(format!(
                    "SwiftUI.Label({label}, systemImage: {}){weight}",
                    string(icon)
                ));
                if icon_only {
                    out.line(".labelStyle(.iconOnly)");
                    // Size the label before the system draws its circular
                    // button: short symbols such as ellipsis would otherwise
                    // produce a smaller button than symbols such as star.
                    if diameter.is_some() {
                        out.line(".font(.system(size: 17)).frame(width: 18, height: 18)");
                    } else if !ctx.toolbar {
                        out.line(".frame(width: 16, height: 16)");
                    }
                }
            }
            None => out.line(format!("SwiftUI.Text(verbatim: {label}){weight}")),
        }
        if arrow {
            out.line("SwiftUI.Image(systemName: \"chevron.down\").font(.system(size: 10, weight: .semibold)).frame(width: 12, height: 12).opacity(0.6)");
            out.close("}");
            out.line(".padding(.trailing, -3)");
        }
        out.close("}");
        if ctx.toolbar && ctx.shared {
            out.line(".menuIndicator(.hidden)");
        }
        // Outside a toolbar a menu is a pull-down button of the platform;
        // an icon-only one is a round icon button without the arrow (or a
        // plain text trigger without an arrow when no icon is given).
        if !ctx.toolbar {
            if element.keyword("shape") == Some("capsule") {
                // A macOS pull-down's AppKit bezel ignores .buttonStyle(.glass).
                // Keep the native menu, remove that bezel, and let the system
                // glass surface provide the capsule around its label.
                if self.platform == Platform::Macos {
                    out.line(".menuStyle(.borderlessButton)");
                }
                out.line(format!(
                    ".bernCapsuleControl(height: {})",
                    self.length(element, "height")
                        .unwrap_or_else(|| "32.0".into())
                ));
            } else if let Some(diameter) = &diameter {
                out.line(".menuStyle(.button)");
                out.line(".menuIndicator(.hidden)");
                if has_icon {
                    out.line(format!(
                        ".bernCircleControl(diameter: {diameter}, prominent: false)"
                    ));
                    out.line(format!(".bernDefaultTooltip({label})"));
                } else {
                    out.line(".bernButtonLook(.flat)");
                    out.line(format!(".frame(height: {diameter})"));
                }
            } else if icon_only {
                out.line(".menuStyle(.button)");
                out.line(".menuIndicator(.hidden)");
                out.line(if has_icon {
                    ".bernButtonLook(.icon)"
                } else {
                    ".bernButtonLook(.flat)"
                });
                if has_icon {
                    out.line(format!(".bernDefaultTooltip({label})"));
                }
            } else {
                out.line(".menuStyle(.button)");
                out.line(".bernButtonLook(.secondary)");
            }
        }
        out.line(format!(
            ".bernControl({}, role: \"menu\", label: {label}, actions: BernControlActions())",
            self.target(element, ctx)
        ));
        self.emit_menu_controls(out, &element.children, ctx);
    }

    /// Walks the children of a `Menu` through `if`, `if let`, `match` and
    /// `ForEach`, calling `leaf` for each `MenuItem` or `Divider`.
    fn menu_walk(&self, out: &mut Out, nodes: &[Node], leaf: &dyn Fn(&mut Out, &Element)) {
        if nodes.is_empty() {
            out.line("SwiftUI.EmptyView()");
            return;
        }
        for node in nodes {
            match node {
                Node::Element(element) if element.kind == "ForEach" => {
                    let (Some(items), Some(template), Some(Prop::Key { name, .. })) = (
                        element.expr("items"),
                        &element.template,
                        element.prop("key"),
                    ) else {
                        continue;
                    };
                    let var = member(&template.var);
                    out.open(format!(
                        "SwiftUI.ForEach({}, id: \\.{}) {{ {var} in",
                        self.expr(items),
                        member(name)
                    ));
                    self.menu_walk(out, &element.children, leaf);
                    out.close("}");
                }
                Node::Element(element) => leaf(out, element),
                Node::If(node) => {
                    for (index, (condition, body)) in node.branches.iter().enumerate() {
                        if index > 0 {
                            out.indent -= 1;
                        }
                        let keyword = if index == 0 { "if" } else { "} else if" };
                        out.open(format!("{keyword} {} {{", self.expr(condition)));
                        self.menu_walk(out, body, leaf);
                    }
                    if !node.otherwise.is_empty() {
                        out.indent -= 1;
                        out.open("} else {");
                        self.menu_walk(out, &node.otherwise, leaf);
                    }
                    out.close("}");
                }
                Node::IfLet(node) => {
                    out.open(format!(
                        "if let {} = {} {{",
                        member(&node.var),
                        self.expr(&node.value)
                    ));
                    self.menu_walk(out, &node.then, leaf);
                    if !node.otherwise.is_empty() {
                        out.indent -= 1;
                        out.open("} else {");
                        self.menu_walk(out, &node.otherwise, leaf);
                    }
                    out.close("}");
                }
                Node::Match(node) => {
                    let def = self.types().enum_def(&node.enum_name).expect("enum");
                    out.open(format!("switch {} {{", self.expr(&node.value)));
                    for arm in &node.arms {
                        out.open(format!("{}:", case_pattern(def, arm)));
                        self.menu_walk(out, &arm.body, leaf);
                        out.indent -= 1;
                    }
                    out.close("}");
                }
                Node::Component(_) => {}
            }
        }
    }

    /// One leaf child (`Divider` or `MenuItem`) inside a `SwiftUI.Menu`.
    fn menu_leaf(&self, out: &mut Out, item: &Element, hide_disabled: bool) {
        if item.kind == "Divider" {
            out.line("SwiftUI.Divider()");
            return;
        }
        if item.kind != "MenuItem" {
            return;
        }
        let visible = item.expr("enabled").filter(|_| hide_disabled);
        if let Some(visible) = visible {
            out.open(format!("if {} {{", self.expr(visible)));
        }
        let item_label = self.text_prop(item, "label").unwrap_or_default();
        let (action, _) = self.pressed(item);
        match item.expr("checked") {
            Some(checked) => {
                out.open(format!(
                    "SwiftUI.Toggle(isOn: SwiftUI.Binding(get: {{ {} }}, set: {{ _ in {action} }})) {{",
                    self.expr(checked)
                ));
                match item.icon("icon") {
                    Some(icon) if Self::uses_custom_icon(icon) => out.line(format!(
                        "BernIconLabel(title: {item_label}, icon: {})",
                        string(icon)
                    )),
                    Some(icon) => out.line(format!(
                        "SwiftUI.Label({item_label}, systemImage: {})",
                        string(icon)
                    )),
                    None => out.line(format!("SwiftUI.Text(verbatim: {item_label})")),
                }
                out.close("}");
            }
            None => {
                let role = if item.keyword("role") == Some("destructive") {
                    "role: .destructive, "
                } else {
                    ""
                };
                out.open(format!("SwiftUI.Button({role}action: {{"));
                out.line(&action);
                out.close("}) {");
                out.indent += 1;
                match item.icon("icon") {
                    Some(icon) if Self::uses_custom_icon(icon) => out.line(format!(
                        "BernIconLabel(title: {item_label}, icon: {})",
                        string(icon)
                    )),
                    Some(icon) => out.line(format!(
                        "SwiftUI.Label({item_label}, systemImage: {})",
                        string(icon)
                    )),
                    None => out.line(format!("SwiftUI.Text(verbatim: {item_label})")),
                }
                out.close("}");
            }
        }
        if let Some(line) = self.shortcut_line(item, Some(&action)) {
            out.line(line);
        }
        if let Some(enabled) = item.expr("enabled") {
            out.line(format!(".disabled(!({}))", self.expr(enabled)));
        }
        if visible.is_some() {
            out.close("}");
        }
    }

    /// Formats the `.bernControl(...)` call for a single `MenuItem`.
    fn menu_item_control_modifier(&self, item: &Element, ctx: &Ctx) -> String {
        let item_label = self.text_prop(item, "label").unwrap_or_default();
        let (action, file) = self.pressed(item);
        let enabled = item
            .expr("enabled")
            .map(|expr| self.expr(expr))
            .unwrap_or_else(|| "true".into());
        let checked = item
            .expr("checked")
            .map(|expr| {
                format!(
                    ", value: {{ ({}) ? \"checked\" : \"unchecked\" }}",
                    self.expr(expr)
                )
            })
            .unwrap_or_default();
        format!(
            ".bernControl({}, role: \"button\", label: {item_label}, enabled: {enabled}, actions: BernControlActions(activate: {{ {action} }}{file}{checked}))",
            self.target(item, ctx)
        )
    }

    /// Registers a `Menu`'s `MenuItem`s on the menu button so external entries
    /// reach them while closed. Purely static menus chain `.bernControl(...)`
    /// directly; dynamic menus register through a non-interactive `.background`
    /// view tree so control-flow scopes and `.bernItemKey` stay intact.
    fn emit_menu_controls(&self, out: &mut Out, children: &[Node], ctx: &Ctx) {
        if !has_dynamic_menu_items(children) {
            for node in children {
                if let Node::Element(item) = node
                    && item.kind == "MenuItem"
                {
                    out.line(self.menu_item_control_modifier(item, ctx));
                }
            }
            return;
        }
        if !has_menu_item(children) {
            return;
        }
        out.open(".background {");
        out.open("SwiftUI.ZStack {");
        self.menu_control_nodes(out, children, ctx);
        out.close("}");
        out.line(".allowsHitTesting(false)");
        out.close("}");
    }

    fn menu_control_nodes(&self, out: &mut Out, nodes: &[Node], ctx: &Ctx) {
        for node in nodes {
            match node {
                Node::Element(item) if item.kind == "MenuItem" => {
                    out.line(format!(
                        "SwiftUI.Color.clear{}",
                        self.menu_item_control_modifier(item, ctx)
                    ));
                }
                Node::Element(element) if element.kind == "ForEach" => {
                    if !has_menu_item(&element.children) {
                        continue;
                    }
                    let (Some(items), Some(template), Some(Prop::Key { name, .. })) = (
                        element.expr("items"),
                        &element.template,
                        element.prop("key"),
                    ) else {
                        continue;
                    };
                    let var = member(&template.var);
                    let key_member = member(name);
                    out.open(format!(
                        "SwiftUI.ForEach({}, id: \\.{key_member}) {{ {var} in",
                        self.expr(items)
                    ));
                    out.open("SwiftUI.Group {");
                    self.menu_control_nodes(out, &element.children, ctx);
                    out.close("}");
                    out.line(format!(".bernItemKey({var}.{key_member})"));
                    out.close("}");
                }
                Node::Element(_) | Node::Component(_) => {}
                Node::If(node) => {
                    if !has_menu_item_in_if(node) {
                        continue;
                    }
                    for (index, (condition, body)) in node.branches.iter().enumerate() {
                        if index > 0 {
                            out.indent -= 1;
                        }
                        let keyword = if index == 0 { "if" } else { "} else if" };
                        out.open(format!("{keyword} {} {{", self.expr(condition)));
                        if has_menu_item(body) {
                            self.menu_control_nodes(out, body, ctx);
                        } else {
                            out.line("SwiftUI.EmptyView()");
                        }
                    }
                    if has_menu_item(&node.otherwise) {
                        out.indent -= 1;
                        out.open("} else {");
                        self.menu_control_nodes(out, &node.otherwise, ctx);
                    }
                    out.close("}");
                }
                Node::IfLet(node) => {
                    let has_then = has_menu_item(&node.then);
                    let has_else = has_menu_item(&node.otherwise);
                    if !has_then && !has_else {
                        continue;
                    }
                    if has_then {
                        out.open(format!(
                            "if let {} = {} {{",
                            member(&node.var),
                            self.expr(&node.value)
                        ));
                        self.menu_control_nodes(out, &node.then, ctx);
                    } else {
                        out.open(format!("if ({}) != nil {{", self.expr(&node.value)));
                        out.line("SwiftUI.EmptyView()");
                    }
                    if has_else {
                        out.indent -= 1;
                        out.open("} else {");
                        self.menu_control_nodes(out, &node.otherwise, ctx);
                    }
                    out.close("}");
                }
                Node::Match(node) => {
                    if !node.arms.iter().any(|arm| has_menu_item(&arm.body)) {
                        continue;
                    }
                    let def = self.types().enum_def(&node.enum_name).expect("enum");
                    out.open(format!("switch {} {{", self.expr(&node.value)));
                    for arm in &node.arms {
                        let arm_has_items = has_menu_item(&arm.body);
                        let pattern = if arm_has_items {
                            case_pattern(def, arm)
                        } else if let Some(index) = arm.variant {
                            format!("case .{}", case(&def.variants[index as usize].name))
                        } else {
                            "default".into()
                        };
                        out.open(format!("{pattern}:"));
                        if arm_has_items {
                            self.menu_control_nodes(out, &arm.body, ctx);
                        } else {
                            out.line("SwiftUI.EmptyView()");
                        }
                        out.indent -= 1;
                    }
                    out.close("}");
                }
            }
        }
    }

    /// `Menu` on watchOS, which has no pull-down menu: a button opening a
    /// Crown-scrollable sheet of the menu's items.
    fn watch_menu(
        &self,
        out: &mut Out,
        element: &Element,
        hide_disabled: bool,
        label: &str,
        ctx: &Ctx,
    ) {
        let icon_only = element.keyword("style") == Some("icon");
        let bold = element.keyword("bold") == Some("true");
        let weight = if bold { ".fontWeight(.bold)" } else { "" };
        let diameter = self
            .length(element, "height")
            .filter(|_| icon_only && !ctx.toolbar);
        out.open(format!("BernWatchMenu(labelText: {label}) {{"));
        match element.icon("icon") {
            Some(icon) if Self::uses_custom_icon(icon) => {
                if icon_only {
                    out.line(format!(
                        "BernIcon(name: {}).accessibilityLabel(SwiftUI.Text(verbatim: {label}))",
                        string(icon)
                    ));
                } else {
                    out.line(format!(
                        "BernIconLabel(title: {label}, icon: {}, bold: {bold})",
                        string(icon)
                    ));
                }
            }
            Some(icon) => {
                out.line(format!(
                    "SwiftUI.Label({label}, systemImage: {}){weight}",
                    string(icon)
                ));
                if icon_only {
                    out.line(".labelStyle(.iconOnly)");
                }
            }
            None => out.line(format!("SwiftUI.Text(verbatim: {label}){weight}")),
        }
        out.close("} items: { bernDismissMenu in");
        out.indent += 1;
        self.menu_walk(out, &element.children, &|out, item| {
            self.watch_menu_leaf(out, item, hide_disabled);
        });
        out.close("}");
        if !ctx.toolbar {
            if element.keyword("shape") == Some("capsule") {
                out.line(format!(
                    ".bernCapsuleControl(height: {})",
                    self.length(element, "height")
                        .unwrap_or_else(|| "32.0".into())
                ));
            } else if let Some(diameter) = &diameter {
                out.line(format!(
                    ".bernCircleControl(diameter: {diameter}, prominent: false)"
                ));
            } else if icon_only {
                out.line(".bernButtonLook(.icon)");
            } else {
                out.line(".bernButtonLook(.secondary)");
            }
        }
        out.line(format!(
            ".bernControl({}, role: \"menu\", label: {label}, actions: BernControlActions())",
            self.target(element, ctx)
        ));
        self.emit_menu_controls(out, &element.children, ctx);
    }

    /// One leaf child (`Divider` or `MenuItem`) inside a watchOS `BernWatchMenu`.
    fn watch_menu_leaf(&self, out: &mut Out, item: &Element, hide_disabled: bool) {
        if item.kind == "Divider" {
            out.line("SwiftUI.Divider()");
            return;
        }
        if item.kind != "MenuItem" {
            return;
        }
        let visible = item.expr("enabled").filter(|_| hide_disabled);
        if let Some(visible) = visible {
            out.open(format!("if {} {{", self.expr(visible)));
        }
        let item_label = self.text_prop(item, "label").unwrap_or_default();
        let (action, _) = self.pressed(item);
        let role = if item.keyword("role") == Some("destructive") {
            "role: .destructive, "
        } else {
            ""
        };
        out.open(format!("SwiftUI.Button({role}action: {{"));
        out.line("bernDismissMenu()");
        out.line(&action);
        out.close("}) {");
        out.indent += 1;
        if let Some(checked) = item.expr("checked") {
            out.open("SwiftUI.HStack {");
            match item.icon("icon") {
                Some(icon) if Self::uses_custom_icon(icon) => out.line(format!(
                    "BernIconLabel(title: {item_label}, icon: {})",
                    string(icon)
                )),
                Some(icon) => out.line(format!(
                    "SwiftUI.Label({item_label}, systemImage: {})",
                    string(icon)
                )),
                None => out.line(format!("SwiftUI.Text(verbatim: {item_label})")),
            }
            out.open(format!("if {} {{", self.expr(checked)));
            out.line("SwiftUI.Spacer()");
            out.line("SwiftUI.Image(systemName: \"checkmark\")");
            out.close("}");
            out.close("}");
        } else {
            match item.icon("icon") {
                Some(icon) if Self::uses_custom_icon(icon) => out.line(format!(
                    "BernIconLabel(title: {item_label}, icon: {})",
                    string(icon)
                )),
                Some(icon) => out.line(format!(
                    "SwiftUI.Label({item_label}, systemImage: {})",
                    string(icon)
                )),
                None => out.line(format!("SwiftUI.Text(verbatim: {item_label})")),
            }
        }
        out.close("}");
        if let Some(enabled) = item.expr("enabled") {
            out.line(format!(".disabled(!({}))", self.expr(enabled)));
        }
        if visible.is_some() {
            out.close("}");
        }
    }

    pub(super) fn search_palette(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let field = self.field(element, "value").expect("search field");
        let prompt = self
            .text_prop(element, "prompt")
            .unwrap_or_else(|| "\"\"".into());
        let panel_prompt = self
            .text_prop(element, "panel_prompt")
            .unwrap_or_else(|| prompt.clone());
        let shortcut = self
            .shortcut(element)
            .map(|s| format!(", shortcut: {s}"))
            .unwrap_or_default();
        let icon_only = if element.keyword("display") == Some("icon") {
            ", iconOnly: true"
        } else {
            ""
        };
        out.open(format!("BernSearchPalette(text: {}, prompt: {prompt}, panelPrompt: {panel_prompt}, target: {}, width: {}, height: {}{shortcut}{icon_only}) {{",
            self.binding_of(&field), self.target(element, ctx), double(element.number("width").unwrap_or(640.0)), double(element.number("height").unwrap_or(480.0))));
        self.nodes(
            out,
            &element.children,
            &Ctx {
                toolbar: false,
                ..ctx.clone()
            },
        );
        out.close("}");
    }

    /// A search field in the page: toolbars and sidebars realize their
    /// own.
    pub(super) fn page_search(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let field = self.field(element, "value").expect("search field");
        let prompt = self
            .text_prop(element, "prompt")
            .unwrap_or_else(|| "\"\"".into());
        let submit = element
            .action
            .as_ref()
            .map(|action| format!(", submit: {{ {} }}", self.action(action)))
            .unwrap_or_default();
        let size = [
            ("height", "height"),
            ("font_size", "fontSize"),
            ("width", "width"),
        ]
        .iter()
        .filter_map(|(prop, name)| {
            element
                .number(prop)
                .map(|value| format!(", {name}: {}", double(value)))
        })
        .collect::<String>();
        let suggest = if element.keyword("suggest") == Some("true") {
            ", suggest: true"
        } else {
            ""
        };
        let auto_focus = if element.keyword("auto_focus") == Some("true") {
            ", autoFocus: true"
        } else {
            ""
        };
        out.open(format!(
            "BernSearchField(text: {}, prompt: {prompt}, target: {}{size}{suggest}{auto_focus}{submit}) {{",
            self.binding_of(&field),
            self.target(element, ctx)
        ));
        if element.children.is_empty() {
            out.line("SwiftUI.EmptyView()");
        } else {
            self.nodes(
                out,
                &element.children,
                &Ctx {
                    toolbar: false,
                    ..ctx.clone()
                },
            );
        }
        out.close("}");
    }

    pub(super) fn search_item(&self, out: &mut Out, element: &Element, ctx: &Ctx) {
        let label = self.text_prop(element, "label").unwrap_or_default();
        let (action, file) = self.pressed(element);
        let navigation = element
            .expr("navigation")
            .map(|e| self.expr(e))
            .unwrap_or_else(|| "true".into());
        out.open(format!("BernSearchItem(target: {}, label: {label}, navigation: {navigation}, actions: BernControlActions(activate: {{ {action} }}{file})) {{", self.target(element, ctx)));
        if element.children.is_empty() {
            out.line(format!(
                "BernSearchRow(label: {label}, icon: {}, detail: {}, hint: {})",
                element
                    .icon("icon")
                    .map(string)
                    .unwrap_or_else(|| "nil".into()),
                self.text_prop(element, "detail")
                    .unwrap_or_else(|| "\"\"".into()),
                self.text_prop(element, "hint")
                    .unwrap_or_else(|| "\"\"".into())
            ));
        } else {
            self.nodes(out, &element.children, ctx);
        }
        out.close("}");
    }
}

fn has_dynamic_menu_items(nodes: &[Node]) -> bool {
    nodes.iter().any(|node| match node {
        Node::Element(element) => element.kind == "ForEach",
        Node::If(_) | Node::IfLet(_) | Node::Match(_) => true,
        Node::Component(_) => false,
    })
}

fn has_menu_item(nodes: &[Node]) -> bool {
    nodes.iter().any(|node| match node {
        Node::Element(element) if element.kind == "MenuItem" => true,
        Node::Element(element) if element.kind == "ForEach" => has_menu_item(&element.children),
        Node::Element(_) | Node::Component(_) => false,
        Node::If(node) => has_menu_item_in_if(node),
        Node::IfLet(node) => has_menu_item(&node.then) || has_menu_item(&node.otherwise),
        Node::Match(node) => node.arms.iter().any(|arm| has_menu_item(&arm.body)),
    })
}

fn has_menu_item_in_if(node: &IfNode) -> bool {
    node.branches.iter().any(|(_, body)| has_menu_item(body)) || has_menu_item(&node.otherwise)
}

fn contains_toolbar_control_group(nodes: &[Node]) -> bool {
    nodes.iter().any(contains_toolbar_control_group_node)
}

fn contains_toolbar_control_group_node(node: &Node) -> bool {
    match node {
        Node::Element(element) => element.kind == "ControlGroup",
        Node::If(node) => {
            node.branches
                .iter()
                .any(|(_, body)| contains_toolbar_control_group(body))
                || contains_toolbar_control_group(&node.otherwise)
        }
        Node::IfLet(node) => {
            contains_toolbar_control_group(&node.then)
                || contains_toolbar_control_group(&node.otherwise)
        }
        Node::Match(node) => node
            .arms
            .iter()
            .any(|arm| contains_toolbar_control_group(&arm.body)),
        Node::Component(_) => false,
    }
}
