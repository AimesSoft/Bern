use bern::prelude::*;
use super::ToolKind;

#[queries]
pub trait CanvasQueries {
    #[reads(brush)]
    fn active_tool(&self, answer: Answer<ToolKind>);
}

#[queries]
pub trait LayerQueries {
    #[reads(layers)]
    fn layer_count(&self, answer: Answer<i64>);
}
