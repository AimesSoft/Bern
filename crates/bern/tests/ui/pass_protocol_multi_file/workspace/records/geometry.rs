use super::super::ToolKind;

#[value]
pub struct Brush {
    pub tool: ToolKind,
    pub size: f64,
}
