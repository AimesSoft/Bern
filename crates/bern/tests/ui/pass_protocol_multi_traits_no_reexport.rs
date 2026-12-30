#[bern::protocol(namespace = "editor", version = 1)]
pub mod editor {
    pub mod types {
        #[value]
        pub struct Brush {
            pub size: f64,
        }
    }

    pub mod state {
        use super::types::Brush;

        #[state]
        pub struct State {
            pub brush: Brush,
            pub count: i64,
        }
    }

    pub mod canvas {
        use bern::prelude::*;
        use super::types::Brush;

        #[commands]
        pub trait Commands {
            fn set_brush(&mut self, brush: Brush) -> Result<(), CommandError>;
        }
    }

    pub mod counter {
        use bern::prelude::*;

        #[commands]
        pub trait Commands {
            fn increment(&mut self, delta: i64) -> Result<(), CommandError>;
        }
    }
}

struct EditorEngine {
    state: editor::state::State,
}

impl editor::canvas::Commands for EditorEngine {
    fn set_brush(&mut self, brush: editor::types::Brush) -> Result<(), bern::CommandError> {
        self.state.brush = brush;
        Ok(())
    }
}

impl editor::counter::Commands for EditorEngine {
    fn increment(&mut self, delta: i64) -> Result<(), bern::CommandError> {
        self.state.count += delta;
        Ok(())
    }
}

impl editor::Engine for EditorEngine {
    fn state(&self) -> &editor::state::State {
        &self.state
    }
}

fn main() {
    let engine = EditorEngine {
        state: editor::state::State {
            brush: editor::types::Brush { size: 1.0 },
            count: 0,
        },
    };
    let _adapter = editor::Adapter(engine);
    let _ = editor::descriptor();
    let _ = editor::calls::set_brush;
    let _ = editor::calls::increment;
    let _ = editor::current_state();
}
