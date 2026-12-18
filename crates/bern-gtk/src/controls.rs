//! Mounted controls by target. External entries operate them through the
//! same closures the user's input runs.

use crate::Ctx;
use crate::reactive::on_cleanup;
use crate::windows::Win;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::{Rc, Weak};

/// Selects an option by name; false when there is no such option.
pub(crate) type Select = Rc<dyn Fn(&str) -> bool>;

/// What a control can do, each the same closure its widget runs.
#[derive(Default, Clone)]
pub(crate) struct Actions {
    pub(crate) activate: Option<Rc<dyn Fn()>>,
    pub(crate) edit: Option<Rc<dyn Fn(String)>>,
    pub(crate) submit: Option<Rc<dyn Fn()>>,
    pub(crate) set_bool: Option<Rc<dyn Fn(bool)>>,
    pub(crate) set_number: Option<Rc<dyn Fn(f64)>>,
    /// Select an option by its name; false when there is no such option.
    pub(crate) select: Option<Select>,
    /// Go back; false when there is nothing to go back to.
    pub(crate) back: Option<Rc<dyn Fn() -> bool>>,
    pub(crate) value: Option<Rc<dyn Fn() -> Option<String>>>,
    /// Take the keyboard focus.
    pub(crate) focus: Option<Rc<dyn Fn()>>,
    /// Take a file as if the user chose or dropped it, then act.
    pub(crate) set_file: Option<Rc<dyn Fn(String)>>,
    /// The kinds of file `set_file` takes.
    pub(crate) file_kinds: Option<&'static str>,
}

#[derive(Clone)]
pub(crate) struct Entry {
    pub(crate) target: String,
    pub(crate) win: Weak<Win>,
    pub(crate) role: &'static str,
    pub(crate) label: Option<Rc<dyn Fn() -> String>>,
    pub(crate) enabled: Option<Rc<dyn Fn() -> bool>>,
    pub(crate) actions: Actions,
    pub(crate) shown: Vec<crate::reactive::Cell<bool>>,
}

impl Entry {
    fn is_shown(&self) -> bool {
        self.shown.iter().all(|cell| cell.peek())
    }
}

thread_local! {
    static CONTROLS: RefCell<BTreeMap<u64, Entry>> = const { RefCell::new(BTreeMap::new()) };
    static NEXT: Cell<u64> = const { Cell::new(1) };
}

/// Public entry point for generated `NativeView` wrappers to register a
/// declared Bern control entry in the CLI registry without exposing internal
/// control structures.
#[derive(Default, Clone)]
pub struct NativeControlActions {
    pub activate: Option<Rc<dyn Fn()>>,
    pub edit: Option<Rc<dyn Fn(String)>>,
    pub submit: Option<Rc<dyn Fn()>>,
    pub set_bool: Option<Rc<dyn Fn(bool)>>,
    pub set_number: Option<Rc<dyn Fn(f64)>>,
    pub value: Option<Rc<dyn Fn() -> Option<String>>>,
}

/// Register a declared `NativeView` entry in the live UI control table until
/// the enclosing reactive scope ends.
pub fn register_native(
    ctx: &Ctx,
    id: &str,
    role: &'static str,
    label: Option<Rc<dyn Fn() -> String>>,
    enabled: Option<Rc<dyn Fn() -> bool>>,
    actions: NativeControlActions,
) {
    register(
        ctx,
        id,
        role,
        label,
        enabled,
        Actions {
            activate: actions.activate,
            edit: actions.edit,
            submit: actions.submit,
            set_bool: actions.set_bool,
            set_number: actions.set_number,
            value: actions.value,
            ..Actions::default()
        },
    );
}

/// Register a control of the context's window until the current scope
/// ends.
pub(crate) fn register(
    ctx: &Ctx,
    id: &str,
    role: &'static str,
    label: Option<Rc<dyn Fn() -> String>>,
    enabled: Option<Rc<dyn Fn() -> bool>>,
    actions: Actions,
) {
    mount(Entry {
        target: ctx.target(id),
        win: Rc::downgrade(ctx.win()),
        role,
        label,
        enabled,
        actions,
        shown: ctx.shown_cells(),
    });
}

/// Mount `entry` until the current scope ends.
pub(crate) fn mount(entry: Entry) {
    let token = NEXT.with(|next| {
        let token = next.get();
        next.set(token + 1);
        token
    });
    CONTROLS.with(|controls| controls.borrow_mut().insert(token, entry));
    on_cleanup(move || {
        CONTROLS.with(|controls| controls.borrow_mut().remove(&token));
    });
}

pub(crate) fn entries() -> Vec<Entry> {
    CONTROLS.with(|controls| {
        controls
            .borrow()
            .values()
            .filter(|entry| entry.is_shown())
            .cloned()
            .collect()
    })
}

/// The mounted control of `id` in the context, as a shortcut reaches it.
pub(crate) fn find(ctx: &Ctx, id: &str) -> Option<Entry> {
    let target = ctx.target(id);
    CONTROLS.with(|controls| {
        controls
            .borrow()
            .values()
            .rev()
            .find(|entry| entry.target == target && entry.is_shown())
            .cloned()
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::reactive::Scope;

    /// A control of no window, with nothing to do yet.
    pub(crate) fn entry(target: &str, role: &'static str) -> Entry {
        Entry {
            target: target.into(),
            win: Weak::new(),
            role,
            label: None,
            enabled: None,
            actions: Actions::default(),
            shown: Vec::new(),
        }
    }

    fn targets() -> Vec<String> {
        entries().into_iter().map(|entry| entry.target).collect()
    }

    #[test]
    fn controls_stay_mounted_while_their_scope_lasts() {
        let (first, second) = (Scope::detached(), Scope::detached());
        first.run(|| mount(entry("main/save", "button")));
        second.run(|| mount(entry("main/quit", "button")));
        first.run(|| mount(entry("main/undo", "button")));
        assert_eq!(targets(), ["main/save", "main/quit", "main/undo"]);
        first.dispose();
        assert_eq!(targets(), ["main/quit"]);
        second.dispose();
        assert!(entries().is_empty());
    }
}
