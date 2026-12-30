use bern::prelude::*;

#[commands]
pub trait LayerCommands {
    fn add_layer(&mut self, name: String) -> Result<i64, CommandError>;
}

#[events]
pub trait LayerEvents {
    fn layer_added(&self, id: i64);
}
