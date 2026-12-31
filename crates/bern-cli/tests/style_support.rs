//! Stack hover support stays identical across every target.

use bern_ir::style::StyleState;
use bern_target_api::Target;

#[test]
fn stack_hover_style_support_matches_shared_matrix_on_every_target() {
    let descriptors = [
        ("swiftui", bern_backend_swiftui::SwiftUiMacos.descriptor()),
        ("web", bern_backend_web::WebBrowser.descriptor()),
        ("gtk", bern_backend_gtk::GtkLinux.descriptor()),
        ("qt", bern_backend_qt::QtLinux.descriptor()),
        ("winui3", bern_backend_winui3::WinUi3Windows.descriptor()),
        ("compose", bern_backend_compose::ComposeAndroid.descriptor()),
        ("gpui", bern_backend_gpui::Gpui::LINUX.descriptor()),
        (
            "gpui-md3e",
            bern_backend_gpui::Gpui::MD3E_LINUX.descriptor(),
        ),
    ];
    for (name, descriptor) in descriptors {
        let stack = descriptor
            .styles
            .iter()
            .find(|support| support.component == "Stack")
            .unwrap_or_else(|| panic!("{name} declares no Stack style support"));
        let hover = stack
            .states
            .iter()
            .find(|(state, _)| *state == StyleState::Hover)
            .map(|(_, effects)| *effects)
            .unwrap_or(&[]);
        assert_eq!(
            hover,
            &["background", "scale", "shadow"],
            "{name} Stack hover support must match the shared background/scale/shadow matrix"
        );
    }
}
