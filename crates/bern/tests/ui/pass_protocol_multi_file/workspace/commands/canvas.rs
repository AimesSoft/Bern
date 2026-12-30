use bern::prelude::*;
use super::super::Brush;

#[commands]
pub trait CanvasCommands {
    fn set_brush(&mut self, brush: Brush) -> Result<(), CommandError>;
}
