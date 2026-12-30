use super::Brush;

#[state]
pub struct State {
    #[content]
    pub title: String,
    pub brush: Brush,
    pub layers: i64,
    #[per_session]
    pub zoom: f64,
}
