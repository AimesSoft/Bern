//! XInput2 tablet-tool support for the X11 backend.
//!
//! Wacom-style drivers expose a tablet pen/eraser as an absolute slave pointer
//! with Abs X/Y/Pressure/Tilt valuators. The points are routed through XI2's
//! master-pointer group, with `sourceid` identifying the physical tool device.
//! Proximity changes are reported by the wacom driver through the per-device
//! `Wacom Serial IDs` property; libinput/XWayland does not expose an equivalent
//! X11 event, so window leave still ends the local proximity state.

use gpui::{Modifiers, MouseButton, NavigationDirection, Pixels, Point, StylusDevice, StylusEvent, StylusPhase, point, px};
use gpui_util::collections::{FxHashMap, FxHashSet};
use x11rb::{
    protocol::{
        xinput::{self, ConnectionExt as _, DeviceId, DeviceType, Fp3232, PropertyFlag},
        xproto::{self, ConnectionExt as _},
    },
    xcb_ffi::XCBConnection,
};

use super::{get_reply, get_valuator_axis_index};

use crate::linux::{is_within_click_distance, platform::DOUBLE_CLICK_INTERVAL};

const WACOM_SERIAL_IDS_PROPERTY: &[u8] = b"Wacom Serial IDs";
const HOVER_DISTANCE: f32 = 0.8;

/// Atom IDs used to identify tablet valuators and proximity properties.
#[derive(Clone, Copy)]
pub(crate) struct X11TabletAtoms {
    pub(crate) abs_x: xproto::Atom,
    pub(crate) abs_y: xproto::Atom,
    pub(crate) abs_pressure: xproto::Atom,
    pub(crate) abs_tilt_x: xproto::Atom,
    pub(crate) abs_tilt_y: xproto::Atom,
    pub(crate) abs_wheel: xproto::Atom,
    pub(crate) wacom_serial_ids: xproto::Atom,
}

impl X11TabletAtoms {
    pub(crate) fn query(connection: &XCBConnection) -> anyhow::Result<Self> {
        let intern = |name: &[u8]| -> anyhow::Result<xproto::Atom> {
            Ok(get_reply(
                || format!("Failed to intern X11 atom {:?}", String::from_utf8_lossy(name)),
                connection.intern_atom(false, name),
            )?
            .atom)
        };
        Ok(Self {
            abs_x: intern(b"Abs X")?,
            abs_y: intern(b"Abs Y")?,
            abs_pressure: intern(b"Abs Pressure")?,
            abs_tilt_x: intern(b"Abs Tilt X")?,
            abs_tilt_y: intern(b"Abs Tilt Y")?,
            abs_wheel: intern(b"Abs Wheel")?,
            wacom_serial_ids: intern(WACOM_SERIAL_IDS_PROPERTY)?,
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct X11TabletAxis {
    pub(crate) number: u16,
    pub(crate) min: f32,
    pub(crate) max: f32,
}

impl X11TabletAxis {
    fn normalize(self, raw: f32) -> f32 {
        let span = (self.max - self.min).abs();
        if span > 1.0e-6 {
            ((raw - self.min) / span).clamp(0.0, 1.0)
        } else if raw.is_finite() {
            if raw != 0.0 { 1.0 } else { 0.0 }
        } else {
            0.0
        }
    }
}

/// Description of a Wacom/libinput tablet tool exposed as an XI2 slave pointer.
#[derive(Clone, Debug)]
pub(crate) struct X11TabletDevice {
    pub(crate) device: StylusDevice,
    pub(crate) pressure: Option<X11TabletAxis>,
    pub(crate) tilt_x: Option<X11TabletAxis>,
    pub(crate) tilt_y: Option<X11TabletAxis>,
    pub(crate) wheel: Option<X11TabletAxis>,
}

fn fp3232_to_f32(value: Fp3232) -> f32 {
    value.integral as f32 + value.frac as f32 / u32::MAX as f32
}

pub(crate) fn tablet_device_kind(name: &str) -> Option<StylusDevice> {
    let name = name.to_ascii_lowercase();
    if name.contains("touch")
        || name.contains("finger")
        || name.contains("trackpad")
        || (name.contains("pad") && !name.contains("palm"))
    {
        return None;
    }
    if name.contains("eraser") {
        Some(StylusDevice::Eraser)
    } else if name.contains("cursor") {
        Some(StylusDevice::Mouse)
    } else if name.contains("stylus")
        || name.contains("pen")
        || name.contains("wacom")
        || name.contains("tablet")
        || name.contains("aiptek")
        || name.contains("waltop")
        || name.contains("uc-logic")
        || name.contains("ugee")
    {
        Some(StylusDevice::Pen)
    } else {
        None
    }
}

/// Query all current slave-pointer tablet tools. Device IDs can change while the
/// application is running; `XI_HierarchyChanged` refreshes this map.
pub(crate) fn query_tablet_devices(
    connection: &XCBConnection,
    atoms: &X11TabletAtoms,
) -> FxHashMap<DeviceId, X11TabletDevice> {
    let reply = match get_reply(
        || "Failed to query XInput devices for tablet tools",
        connection.xinput_xi_query_device(0u16),
    ) {
        Ok(reply) => reply,
        Err(err) => {
            log::warn!("{err:#}");
            return Default::default();
        }
    };

    let mut devices = FxHashMap::default();
    for info in reply.infos {
        if info.type_ != DeviceType::SLAVE_POINTER {
            continue;
        }
        let name = String::from_utf8_lossy(&info.name);
        let Some(device) = tablet_device_kind(&name) else {
            continue;
        };
        let mut abs_x = false;
        let mut abs_y = false;
        let mut pressure = None;
        let mut tilt_x = None;
        let mut tilt_y = None;
        let mut wheel = None;

        for class in &info.classes {
            let Some(valuator) = class.data.as_valuator() else {
                continue;
            };
            let axis = X11TabletAxis {
                number: valuator.number,
                min: fp3232_to_f32(valuator.min),
                max: fp3232_to_f32(valuator.max),
            };
            if valuator.label == atoms.abs_x {
                abs_x = true;
            } else if valuator.label == atoms.abs_y {
                abs_y = true;
            } else if valuator.label == atoms.abs_pressure {
                pressure = Some(axis);
            } else if valuator.label == atoms.abs_tilt_x {
                tilt_x = Some(axis);
            } else if valuator.label == atoms.abs_tilt_y {
                tilt_y = Some(axis);
            } else if valuator.label == atoms.abs_wheel {
                wheel = Some(axis);
            }
        }

        if abs_x && abs_y && pressure.is_some() {
            devices.insert(
                info.deviceid,
                X11TabletDevice {
                    device,
                    pressure,
                    tilt_x,
                    tilt_y,
                    wheel,
                },
            );
        }
    }
    devices
}

/// The wacom driver updates this property's last two entries on tool changes:
/// `[usb_id, last_serial, last_tool_id, current_serial, current_tool_id]`.
/// A non-zero current tool/serial means a tool is in proximity; zero means it
/// left proximity.
pub(crate) fn wacom_tool_in_proximity(values: &[u32]) -> Option<bool> {
    let current_serial = *values.get(3)?;
    let current_tool = *values.get(4)?;
    Some(current_tool != 0 || current_serial != 0)
}

/// Maps XInput/Wacom button details to the GPUI mouse button they emulate.
/// X11 details 1/2/3 correspond to the tip, primary barrel button, and
/// secondary barrel button (matching xwayland-tablet-tool's numbering).
pub(crate) fn tablet_button_from_detail(detail: u32) -> Option<MouseButton> {
    match detail {
        1 => Some(MouseButton::Left),
        2 => Some(MouseButton::Right),
        3 => Some(MouseButton::Middle),
        8 => Some(MouseButton::Navigate(NavigationDirection::Back)),
        9 => Some(MouseButton::Navigate(NavigationDirection::Forward)),
        _ => None,
    }
}

/// Whether a tablet button event maps to a stylus button and should be
/// consumed by the tablet path. Unmapped details (e.g. wheel/ring buttons
/// 4-7) must fall through to the generic XInput scroll/button path.
pub(crate) fn tablet_button_event_is_consumed(detail: u32) -> bool {
    tablet_button_from_detail(detail).is_some()
}

fn axis_raw(event: &xinput::ButtonPressEvent, axis: X11TabletAxis) -> Option<f32> {
    let index = get_valuator_axis_index(&event.valuator_mask, axis.number)?;
    event.axisvalues.get(index).map(|value| fp3232_to_f32(*value))
}

fn event_position(event: &xinput::ButtonPressEvent, scale_factor: f32) -> Point<Pixels> {
    // XI2 pointer event coordinates are FP1616 fixed-point pixels.
    let scale_factor = scale_factor.max(0.01);
    point(
        px(event.event_x as f32 / 65536.0 / scale_factor),
        px(event.event_y as f32 / 65536.0 / scale_factor),
    )
}

#[derive(Debug)]
pub(crate) struct X11TabletToolState {
    pub(crate) window: Option<xproto::Window>,
    active: bool,
    position: Point<Pixels>,
    pressure: f32,
    tilt_x: f32,
    tilt_y: f32,
    rotation_deg: f32,
    held: Vec<(u32, MouseButton)>,
    last_click: std::time::Instant,
    last_button: Option<MouseButton>,
    last_location: Point<Pixels>,
    click_count: usize,
}

impl Default for X11TabletToolState {
    fn default() -> Self {
        let now = std::time::Instant::now();
        Self {
            window: None,
            active: false,
            position: point(px(0.0), px(0.0)),
            pressure: 0.0,
            tilt_x: 0.0,
            tilt_y: 0.0,
            rotation_deg: 0.0,
            held: Vec::new(),
            last_click: now,
            last_button: None,
            last_location: point(px(0.0), px(0.0)),
            click_count: 0,
        }
    }
}

impl X11TabletToolState {
    fn ensure_active(&mut self) {
        if !self.active {
            self.active = true;
            self.pressure = 0.0;
            self.tilt_x = 0.0;
            self.tilt_y = 0.0;
            self.rotation_deg = 0.0;
            self.held.clear();
        }
    }

    fn update_axes(&mut self, event: &xinput::ButtonPressEvent, device: &X11TabletDevice) {
        if let Some(pressure) = device.pressure
            && let Some(raw) = axis_raw(event, pressure)
        {
            self.pressure = pressure.normalize(raw);
        }
        if let Some(axis) = device.tilt_x
            && let Some(raw) = axis_raw(event, axis)
        {
            // Wacom/libinput tilt is reported in degrees; GPUI exposes degrees / 90.
            self.tilt_x = (raw / 90.0).clamp(-1.0, 1.0);
        }
        if let Some(axis) = device.tilt_y
            && let Some(raw) = axis_raw(event, axis)
        {
            self.tilt_y = (raw / 90.0).clamp(-1.0, 1.0);
        }
        if let Some(axis) = device.wheel
            && let Some(raw) = axis_raw(event, axis)
        {
            // XWayland/xf86-input-wacom scale rotation to 5 points per degree.
            self.rotation_deg = raw / 5.0;
        }
    }

    fn pressed_button(&self) -> Option<MouseButton> {
        self.held
            .iter()
            .find(|(detail, _)| *detail == 1)
            .or_else(|| self.held.last())
            .map(|(_, button)| *button)
    }

    fn tip_down(&self) -> bool {
        self.held.iter().any(|(detail, _)| *detail == 1)
    }

    fn stylus_event(
        &self,
        phase: StylusPhase,
        button: MouseButton,
        click_count: usize,
        modifiers: Modifiers,
        device: &X11TabletDevice,
    ) -> StylusEvent {
        let pressure = if device.pressure.is_some() {
            self.pressure
        } else if self.tip_down() {
            1.0
        } else {
            0.0
        };
        StylusEvent {
            phase,
            position: self.position,
            pressure: pressure.clamp(0.0, 1.0),
            tilt_x: self.tilt_x.clamp(-1.0, 1.0),
            tilt_y: self.tilt_y.clamp(-1.0, 1.0),
            rotation_deg: self.rotation_deg,
            distance: if self.tip_down() { 0.0 } else { HOVER_DISTANCE },
            device: device.device,
            modifiers,
            button,
            pressed_button: self.pressed_button(),
            click_count,
        }
    }

    pub(crate) fn proximity_in(&mut self) {
        if !self.active {
            self.active = true;
            self.pressure = 0.0;
            self.tilt_x = 0.0;
            self.tilt_y = 0.0;
            self.rotation_deg = 0.0;
            self.held.clear();
        }
    }

    pub(crate) fn motion(
        &mut self,
        event: &xinput::ButtonPressEvent,
        device: &X11TabletDevice,
        modifiers: Modifiers,
        scale_factor: f32,
    ) -> StylusEvent {
        self.ensure_active();
        self.update_axes(event, device);
        self.position = event_position(event, scale_factor);
        let phase = if self.tip_down() || !self.held.is_empty() {
            StylusPhase::Move
        } else {
            StylusPhase::Hover
        };
        self.stylus_event(phase, MouseButton::Left, 0, modifiers, device)
    }

    pub(crate) fn button_press(
        &mut self,
        event: &xinput::ButtonPressEvent,
        device: &X11TabletDevice,
        modifiers: Modifiers,
        scale_factor: f32,
    ) -> Option<StylusEvent> {
        let button = tablet_button_from_detail(event.detail)?;
        self.ensure_active();
        self.update_axes(event, device);
        self.position = event_position(event, scale_factor);
        if self.held.iter().any(|(detail, _)| *detail == event.detail) {
            return None;
        }
        let click_count = if self.last_button == Some(button)
            && self.last_click.elapsed() < DOUBLE_CLICK_INTERVAL
            && is_within_click_distance(self.last_location, self.position)
        {
            self.click_count.saturating_add(1)
        } else {
            1
        };
        self.last_click = std::time::Instant::now();
        self.last_button = Some(button);
        self.last_location = self.position;
        self.click_count = click_count;
        self.held.push((event.detail, button));
        Some(self.stylus_event(
            StylusPhase::Down,
            button,
            click_count,
            modifiers,
            device,
        ))
    }

    pub(crate) fn button_release(
        &mut self,
        event: &xinput::ButtonPressEvent,
        device: &X11TabletDevice,
        modifiers: Modifiers,
        scale_factor: f32,
    ) -> Option<StylusEvent> {
        let button = tablet_button_from_detail(event.detail)?;
        self.ensure_active();
        self.update_axes(event, device);
        self.position = event_position(event, scale_factor);
        let index = self
            .held
            .iter()
            .position(|(detail, _)| *detail == event.detail)?;
        self.held.remove(index);
        if event.detail == 1 {
            self.pressure = 0.0;
        }
        Some(self.stylus_event(
            StylusPhase::Up,
            button,
            self.click_count,
            modifiers,
            device,
        ))
    }

    /// Release any held buttons and emit proximity-out when the tool is active.
    pub(crate) fn proximity_out(
        &mut self,
        device: &X11TabletDevice,
        modifiers: Modifiers,
    ) -> Vec<StylusEvent> {
        if !self.active {
            self.window = None;
            return Vec::new();
        }
        let mut events = Vec::new();
        let click_count = self.click_count;
        while let Some((detail, button)) = self.held.pop() {
            if detail == 1 {
                self.pressure = 0.0;
            }
            events.push(self.stylus_event(
                StylusPhase::Up,
                button,
                click_count,
                modifiers,
                device,
            ));
        }
        self.pressure = 0.0;
        self.tilt_x = 0.0;
        self.tilt_y = 0.0;
        self.rotation_deg = 0.0;
        events.push(self.stylus_event(
            StylusPhase::ProximityOut,
            MouseButton::Left,
            0,
            modifiers,
            device,
        ));
        self.reset_proximity();
        events
    }

    fn reset_proximity(&mut self) {
        self.active = false;
        self.window = None;
        self.pressure = 0.0;
        self.tilt_x = 0.0;
        self.tilt_y = 0.0;
        self.rotation_deg = 0.0;
        self.held.clear();
    }
}

/// Remove tool state for tablet devices that disappeared during
/// `XI_HierarchyChanged`, releasing held buttons and proximity like the
/// Wayland `Removed` path. Returns `(window, events)` ready for dispatch.
pub(crate) fn release_removed_tablet_tools(
    tools: &mut FxHashMap<DeviceId, X11TabletToolState>,
    old_devices: &FxHashMap<DeviceId, X11TabletDevice>,
    valid_devices: &FxHashSet<DeviceId>,
    modifiers: Modifiers,
) -> Vec<(xproto::Window, Vec<StylusEvent>)> {
    let removed: Vec<_> = tools
        .keys()
        .copied()
        .filter(|id| !valid_devices.contains(id))
        .collect();
    let mut releases = Vec::new();
    for id in removed {
        let Some(mut tool) = tools.remove(&id) else {
            continue;
        };
        let Some(device) = old_devices.get(&id) else {
            continue;
        };
        let window = tool.window;
        let events = tool.proximity_out(device, modifiers);
        if let Some(window) = window
            && !events.is_empty()
        {
            releases.push((window, events));
        }
    }
    releases
}

/// Check whether an XInput property event is the wacom proximity notification.
pub(crate) fn is_wacom_proximity_event(event: &xinput::PropertyEvent, atoms: &X11TabletAtoms) -> bool {
    event.property == atoms.wacom_serial_ids
        && event.what == PropertyFlag::MODIFIED
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wacom_serial_property_reports_proximity() {
        assert_eq!(wacom_tool_in_proximity(&[891, 1, 2, 1, 2]), Some(true));
        assert_eq!(wacom_tool_in_proximity(&[891, 1, 2, 0, 0]), Some(false));
        assert_eq!(wacom_tool_in_proximity(&[891, 1, 2, 0, 2]), Some(true));
        assert_eq!(wacom_tool_in_proximity(&[891, 1]), None);
    }

    #[test]
    fn tablet_device_name_classification() {
        assert_eq!(
            tablet_device_kind("MisaRin Virtual Wacom Pen stylus"),
            Some(StylusDevice::Pen)
        );
        assert_eq!(
            tablet_device_kind("Wacom One by Wacom M Pen eraser"),
            Some(StylusDevice::Eraser)
        );
        assert_eq!(
            tablet_device_kind("xwayland-tablet stylus"),
            Some(StylusDevice::Pen)
        );
        assert_eq!(
            tablet_device_kind("xwayland-tablet eraser"),
            Some(StylusDevice::Eraser)
        );
        assert_eq!(
            tablet_device_kind("xwayland-tablet cursor"),
            Some(StylusDevice::Mouse)
        );
        assert_eq!(tablet_device_kind("Wacom Intuos Pro Finger touch"), None);
        assert_eq!(tablet_device_kind("xwayland-tablet-pad"), None);
        assert_eq!(tablet_device_kind("SIGMACHIP Lenovo Services M280S"), None);
    }

    #[test]
    fn tablet_button_mapping_matches_wayland() {
        assert_eq!(tablet_button_from_detail(1), Some(MouseButton::Left));
        assert_eq!(tablet_button_from_detail(2), Some(MouseButton::Right));
        assert_eq!(tablet_button_from_detail(3), Some(MouseButton::Middle));
        assert_eq!(
            tablet_button_from_detail(8),
            Some(MouseButton::Navigate(NavigationDirection::Back))
        );
        assert_eq!(tablet_button_from_detail(4), None);
    }

    #[test]
    fn unmapped_tablet_buttons_fall_through_to_generic_xinput() {
        for detail in 4..=7 {
            assert!(
                !tablet_button_event_is_consumed(detail),
                "detail {detail} must reach the generic scroll path"
            );
        }
        for detail in [1, 2, 3, 8, 9] {
            assert!(tablet_button_event_is_consumed(detail));
        }
    }

    fn test_button_event(detail: u32) -> xinput::ButtonPressEvent {
        xinput::ButtonPressEvent {
            detail,
            event: 42,
            ..Default::default()
        }
    }

    fn test_tablet_device() -> X11TabletDevice {
        X11TabletDevice {
            device: StylusDevice::Pen,
            pressure: Some(X11TabletAxis {
                number: 2,
                min: 0.0,
                max: 65535.0,
            }),
            tilt_x: None,
            tilt_y: None,
            wheel: None,
        }
    }

    #[test]
    fn hierarchy_removal_releases_active_tool_and_held_buttons() {
        let device = test_tablet_device();
        let mut tools = FxHashMap::default();
        let mut tool = X11TabletToolState::default();
        tool.window = Some(42);
        tool.proximity_in();
        tool.pressure = 0.5;
        tool.button_press(
            &test_button_event(1),
            &device,
            Modifiers::default(),
            1.1,
        )
        .expect("mapped tip press should emit stylus down");
        tools.insert(7, tool);

        let old_devices = FxHashMap::from_iter([(7, device)]);
        let valid_devices = FxHashSet::default();
        let releases = release_removed_tablet_tools(
            &mut tools,
            &old_devices,
            &valid_devices,
            Modifiers::default(),
        );

        assert!(tools.is_empty());
        assert_eq!(releases.len(), 1);
        let (window, events) = &releases[0];
        assert_eq!(*window, 42);
        let phases: Vec<_> = events.iter().map(|event| event.phase).collect();
        assert_eq!(phases, vec![StylusPhase::Up, StylusPhase::ProximityOut]);
        assert_eq!(events[0].button, MouseButton::Left);
        assert_eq!(events[0].device, StylusDevice::Pen);
    }

    #[test]
    fn hierarchy_removal_keeps_remaining_tools_untouched() {
        let device = test_tablet_device();
        let mut tools = FxHashMap::default();
        let mut tool = X11TabletToolState::default();
        tool.window = Some(42);
        tool.proximity_in();
        tools.insert(7, tool);
        let mut kept = X11TabletToolState::default();
        kept.window = Some(43);
        kept.proximity_in();
        tools.insert(8, kept);

        let old_devices = FxHashMap::from_iter([(7, device.clone()), (8, device)]);
        let valid_devices = FxHashSet::from_iter([8]);
        let releases = release_removed_tablet_tools(
            &mut tools,
            &old_devices,
            &valid_devices,
            Modifiers::default(),
        );

        assert!(tools.contains_key(&8) && !tools.contains_key(&7));
        assert_eq!(releases.len(), 1);
        assert_eq!(releases[0].0, 42);
    }

    #[test]
    fn axis_normalization_clamps_pressure_and_tilt_units() {
        let axis = X11TabletAxis {
            number: 2,
            min: 0.0,
            max: 65535.0,
        };
        assert_eq!(axis.normalize(0.0), 0.0);
        assert!((axis.normalize(32767.5) - 0.5).abs() < 1.0e-3);
        assert_eq!(axis.normalize(70000.0), 1.0);
    }
}
