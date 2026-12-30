#[bern::protocol(namespace = "demo", version = 1)]
pub mod demo {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub count: i64,
    }

    #[commands]
    pub trait PrimaryCommands {
        fn reset(&mut self) -> Result<(), CommandError>;
    }

    #[commands]
    pub trait SecondaryCommands {
        fn reset(&mut self) -> Result<(), CommandError>;
    }
}

fn main() {}
