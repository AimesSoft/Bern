//! Enum definitions for the workspace protocol.

use bern::prelude::*;

#[value]
pub enum ToolKind {
    #[label(tr! { "en" => "Pen" })]
    Pen,
    #[label(tr! { "en" => "Eraser" })]
    Eraser,
}
