#![cfg(any(target_os = "linux", target_os = "freebsd"))]
mod linux;

pub use linux::{current_platform, linux_platform};

#[cfg(all(test, feature = "test-support"))]
mod tablet_tool_tests {
    use gpui::{
        AnyWindowHandle, AppContext as _, Context, InputEvent as _, InteractiveElement as _,
        IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseExitEvent, MouseMoveEvent,
        MouseUpEvent, PinchEvent, PlatformInput, Point, Render, ScrollDelta, ScrollEvent,
        ScrollSource, StatefulInteractiveElement as _, Styled as _, StylusDevice, StylusEvent,
        StylusPhase, TestAppContext, TouchEvent, TouchId, TouchPhase, Window, div, point, px,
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
    fn stylus_cancel_releases_contact_without_clicking(cx: &mut TestAppContext) {
        use std::cell::{Cell, RefCell};
        use std::rc::Rc;

        struct StylusCancelTarget {
            down: Rc<Cell<usize>>,
            up: Rc<Cell<usize>>,
            clicked: Rc<Cell<usize>>,
            up_phase: Rc<RefCell<Option<StylusPhase>>>,
        }

        impl Render for StylusCancelTarget {
            fn render(
                &mut self,
                _window: &mut Window,
                _cx: &mut Context<Self>,
            ) -> impl IntoElement {
                let down = self.down.clone();
                let up = self.up.clone();
                let clicked = self.clicked.clone();
                let up_phase = self.up_phase.clone();
                div()
                    .id("stylus-cancel-target")
                    .size_full()
                    .on_mouse_down(MouseButton::Left, move |_, _, _| {
                        down.set(down.get() + 1);
                    })
                    .on_mouse_up(MouseButton::Left, move |_, window, _| {
                        up.set(up.get() + 1);
                        *up_phase.borrow_mut() = Some(window.stylus_sample().phase);
                    })
                    .on_click(move |_, _, _| {
                        clicked.set(clicked.get() + 1);
                    })
            }
        }

        let down = Rc::new(Cell::new(0));
        let up = Rc::new(Cell::new(0));
        let clicked = Rc::new(Cell::new(0));
        let up_phase = Rc::new(RefCell::new(None));
        let window: AnyWindowHandle = cx
            .add_window({
                let down = down.clone();
                let up = up.clone();
                let clicked = clicked.clone();
                let up_phase = up_phase.clone();
                move |_, _| StylusCancelTarget {
                    down,
                    up,
                    clicked,
                    up_phase,
                }
            })
            .into();
        let position = point(px(100.), px(100.));

        cx.update_window(window, |_, window, cx| {
            window.draw(cx).clear(cx);
            window.dispatch_event(stylus_input(StylusPhase::Down, position), cx);
            assert_eq!(down.get(), 1);

            window.dispatch_event(stylus_input(StylusPhase::Cancel, position), cx);
            assert_eq!(up.get(), 1, "cancel should release an active contact");
            assert_eq!(*up_phase.borrow(), Some(StylusPhase::Cancel));
            assert_eq!(clicked.get(), 0, "cancel must not synthesize a click");
            assert_eq!(window.stylus_sample().phase, StylusPhase::Cancel);

            // A cancel without an active contact must not emit another up.
            window.dispatch_event(stylus_input(StylusPhase::Cancel, position), cx);
            assert_eq!(up.get(), 1);

            // Normal mouse input resets the sample and clicks still work.
            window.dispatch_event(
                MouseMoveEvent {
                    position,
                    pressed_button: None,
                    modifiers: Modifiers::default(),
                }
                .to_platform_input(),
                cx,
            );
            assert_eq!(window.stylus_sample().device, StylusDevice::Mouse);
            window.dispatch_event(
                MouseDownEvent {
                    position,
                    button: MouseButton::Left,
                    modifiers: Modifiers::default(),
                    click_count: 1,
                    first_mouse: false,
                }
                .to_platform_input(),
                cx,
            );
            window.dispatch_event(
                MouseUpEvent {
                    position,
                    button: MouseButton::Left,
                    modifiers: Modifiers::default(),
                    click_count: 1,
                }
                .to_platform_input(),
                cx,
            );
            assert_eq!(down.get(), 2);
            assert_eq!(up.get(), 2);
            assert_eq!(clicked.get(), 1);
        })
        .unwrap();
    }
}
