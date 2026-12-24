//! Held key auto-repeats must not switch input modality back to keyboard.
#![cfg(feature = "test-support")]

use gpui::{
    AnyWindowHandle, AppContext as _, Context, IntoElement, KeyDownEvent, Keystroke, Modifiers,
    MouseMoveEvent, PlatformInput, Render, TestAppContext, Window, div, point, px,
};

struct EmptyView;

impl Render for EmptyView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

#[gpui::test]
fn held_key_down_preserves_mouse_input_modality(cx: &mut TestAppContext) {
    let window = cx.add_window(|_, _| EmptyView);
    let any_window = AnyWindowHandle::from(window);

    cx.update_window(any_window, |_, window, cx| {
        window.dispatch_event(
            PlatformInput::KeyDown(KeyDownEvent {
                keystroke: Keystroke::parse("space").unwrap(),
                is_held: false,
                prefer_character_input: false,
            }),
            cx,
        );
        assert!(
            window.last_input_was_keyboard(),
            "fresh key press should switch input modality to keyboard"
        );

        window.dispatch_event(
            PlatformInput::MouseMove(MouseMoveEvent {
                position: point(px(12.), px(18.)),
                pressed_button: None,
                modifiers: Modifiers::default(),
            }),
            cx,
        );
        assert!(
            !window.last_input_was_keyboard(),
            "mouse movement should switch input modality to mouse"
        );

        window.dispatch_event(
            PlatformInput::KeyDown(KeyDownEvent {
                keystroke: Keystroke::parse("space").unwrap(),
                is_held: true,
                prefer_character_input: false,
            }),
            cx,
        );
        assert!(
            !window.last_input_was_keyboard(),
            "held key auto-repeat must keep mouse input modality"
        );
    })
    .unwrap();
}
