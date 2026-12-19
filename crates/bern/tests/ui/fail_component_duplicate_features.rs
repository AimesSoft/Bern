#[bern::protocol(namespace = "demo", version = 1)]
pub mod demo {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub count: i64,
        pub title: String,
    }

    #[commands]
    pub trait Commands {
        fn add(&mut self, amount: i64) -> Result<(), CommandError>;
        fn rename(&mut self, title: String) -> Result<(), CommandError>;
    }
}

use bern::prelude::*;

#[bern::features]
pub enum PageFeature {
    #[commands(add)]
    Add,
}

#[component(features = PageFeature, features = PageFeature)]
fn page(app: demo::Client) -> impl View {
    ui! { Spacer }
}

fn main() {}
