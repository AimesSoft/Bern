#![cfg(any(target_os = "linux", target_os = "freebsd"))]
mod linux;

pub use linux::{current_platform, linux_platform};
#[cfg(feature = "wayland")]
pub use linux::set_default_refresh_aware_pacing;
#[cfg(not(feature = "wayland"))]
pub fn set_default_refresh_aware_pacing(_enabled: bool) {}
#[cfg(any(feature = "wayland", feature = "x11"))]
pub use gpui_wgpu::{
    WgpuBackendPreference, set_async_presenter_thread_init, set_default_async_present,
    set_default_wgpu_backend_preference,
};

#[cfg(all(test, feature = "test-support"))]
mod tablet_tool_tests {
    use gpui::{
        AnyWindowHandle, AppContext as _, Context, InteractiveElement as _, IntoElement, Modifiers,
        MouseButton, MouseDownEvent, MouseExitEvent, MouseUpEvent, PinchEvent, PlatformInput,
        Point, Render, ScrollDelta, ScrollEvent, ScrollSource, StatefulInteractiveElement as _,
        Styled as _, StylusDevice, StylusEvent, StylusPhase, TestAppContext, TouchEvent, TouchId,
        TouchPhase, Window, div, point, px,
    };

    fn stylus_input(phase: StylusPhase, position: Point<gpui::Pixels>) -> PlatformInput {
        PlatformInput::Stylus(StylusEvent {
            phase,
            position,
            pressure: if matches!(phase, StylusPhase::Down | StylusPhase::Move) {
                0.8
            } else {
                0.0
            },
            tilt_x: 0.25,
            tilt_y: -0.5,
            rotation_deg: 90.0,
            distance: 0.25,
            device: StylusDevice::Pen,
            modifiers: Modifiers::default(),
            button: MouseButton::Left,
            pressed_button: matches!(phase, StylusPhase::Move).then_some(MouseButton::Left),
            click_count: 1,
        })
    }

    struct EmptyView;

    impl Render for EmptyView {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    #[gpui::test]
    fn non_stylus_pointer_inputs_reset_stylus_sample(cx: &mut TestAppContext) {
        let window: AnyWindowHandle = cx.add_window(|_, _| EmptyView).into();
        let position = point(px(40.), px(30.));
        for kind in 0..4 {
            let reset = match kind {
                0 => PlatformInput::MouseExited(MouseExitEvent {
                    position,
                    pressed_button: None,
                    modifiers: Modifiers::default(),
                }),
                1 => PlatformInput::Touch(TouchEvent {
                    id: TouchId(1),
                    phase: TouchPhase::Moved,
                    position,
                    predicted_position: None,
                    force: None,
                }),
                2 => PlatformInput::Scroll(ScrollEvent {
                    position,
                    delta: ScrollDelta::Pixels(point(px(0.), px(0.))),
                    modifiers: Modifiers::default(),
                    touch_phase: TouchPhase::Moved,
                    source: ScrollSource::Pointer,
                }),
                _ => PlatformInput::Pinch(PinchEvent {
                    position,
                    delta: 0.1,
                    modifiers: Modifiers::default(),
                    phase: TouchPhase::Moved,
                }),
            };
            cx.update_window(window, move |_, window, cx| {
                window.dispatch_event(stylus_input(StylusPhase::Move, position), cx);
                let before = window.stylus_sample();
                assert_eq!(before.device, StylusDevice::Pen);
                assert_eq!(before.phase, StylusPhase::Move);
                assert_eq!(before.pressure, 0.8);
                assert_eq!(before.tilt_x, 0.25);
                assert_eq!(before.tilt_y, -0.5);
                assert_eq!(before.rotation_deg, 90.0);
                assert_eq!(before.distance, 0.25);

                window.dispatch_event(reset, cx);
                let after = window.stylus_sample();
                assert_eq!(after.device, StylusDevice::Mouse);
                assert_eq!(after.phase, StylusPhase::Hover);
                assert_eq!(after.pressure, 1.0);
                assert_eq!(after.tilt_x, 0.0);
                assert_eq!(after.tilt_y, 0.0);
                assert_eq!(after.rotation_deg, 0.0);
                assert_eq!(after.distance, 0.0);
            })
            .unwrap();
        }
    }

    #[gpui::test]
    fn stylus_buttons_and_click_counts_reach_mouse_handlers(cx: &mut TestAppContext) {
        use std::cell::RefCell;
        use std::rc::Rc;

        type Log = Rc<RefCell<Vec<(&'static str, MouseButton, usize)>>>;

        struct StylusTarget {
            log: Log,
        }

        impl Render for StylusTarget {
            fn render(
                &mut self,
                _window: &mut Window,
                _cx: &mut Context<Self>,
            ) -> impl IntoElement {
                let mut target = div().id("stylus-target").size_full();
                for button in [MouseButton::Left, MouseButton::Right] {
                    let down_log = self.log.clone();
                    let up_log = self.log.clone();
                    target = target
                        .on_mouse_down(button, move |event: &MouseDownEvent, _, _| {
                            down_log
                                .borrow_mut()
                                .push(("down", event.button, event.click_count));
                        })
                        .on_mouse_up(button, move |event: &MouseUpEvent, _, _| {
                            up_log
                                .borrow_mut()
                                .push(("up", event.button, event.click_count));
                        });
                }
                target
            }
        }

        let log: Log = Rc::default();
        let window: AnyWindowHandle = cx
            .add_window({
                let log = log.clone();
                move |_, _| StylusTarget { log }
            })
            .into();
        let position = point(px(100.), px(100.));

        let with = |phase, button, click_count| {
            let PlatformInput::Stylus(mut event) = stylus_input(phase, position) else {
                unreachable!()
            };
            event.button = button;
            event.click_count = click_count;
            PlatformInput::Stylus(event)
        };

        cx.update_window(window, |_, window, cx| {
            window.draw(cx).clear(cx);
            // A barrel button press while hovering acts as a right click.
            window.dispatch_event(with(StylusPhase::Down, MouseButton::Right, 1), cx);
            window.dispatch_event(with(StylusPhase::Up, MouseButton::Right, 1), cx);
            // A second tip tap carries the platform click count.
            window.dispatch_event(with(StylusPhase::Down, MouseButton::Left, 2), cx);
            window.dispatch_event(with(StylusPhase::Up, MouseButton::Left, 2), cx);
            assert_eq!(window.stylus_sample().device, StylusDevice::Pen);
        })
        .unwrap();

        assert_eq!(
            *log.borrow(),
            vec![
                ("down", MouseButton::Right, 1),
                ("up", MouseButton::Right, 1),
                ("down", MouseButton::Left, 2),
                ("up", MouseButton::Left, 2),
            ]
        );
    }
}
