use bern::prelude::*;

#[bern::protocol(namespace = "workspace", version = 1)]
pub mod workspace {
    mod enums;
    pub use enums::*;

    mod records;
    pub use records::*;

    mod state;
    pub use state::*;

    pub mod commands;
    pub use commands::*;

    #[path = "extra_queries.rs"]
    mod queries;
    pub use queries::*;

    mod inline_events {
        use super::Brush;

        #[events]
        pub trait CanvasEvents {
            fn brush_updated(&self, brush: Brush);
        }
    }
}

struct WorkspaceEngine {
    state: workspace::State,
    next_id: i64,
}

impl workspace::CanvasCommands for WorkspaceEngine {
    fn set_brush(&mut self, brush: workspace::Brush) -> Result<(), CommandError> {
        self.state.brush = brush.clone();
        workspace::emit::brush_updated(brush);
        Ok(())
    }
}

impl workspace::LayerCommands for WorkspaceEngine {
    fn add_layer(&mut self, name: String) -> Result<i64, CommandError> {
        let _ = name;
        self.next_id += 1;
        self.state.layers += 1;
        workspace::emit::layer_added(self.next_id);
        Ok(self.next_id)
    }
}

impl workspace::CanvasQueries for WorkspaceEngine {
    fn active_tool(&self, answer: Answer<workspace::ToolKind>) {
        answer.ok(self.state.brush.tool.clone());
    }
}

impl workspace::LayerQueries for WorkspaceEngine {
    fn layer_count(&self, answer: Answer<i64>) {
        answer.ok(self.state.layers);
    }
}

impl workspace::Engine for WorkspaceEngine {
    fn state(&self) -> &workspace::State {
        &self.state
    }
}

#[component]
pub fn editor_view(app: workspace::Client) -> impl View {
    ui! {
        Column {
            Button(id: apply_brush, label: tr! { "en" => "Apply brush" }) => app.set_brush(app.brush)
            Button(id: add_layer, label: tr! { "en" => "Add layer" }) => app.add_layer(app.title)
            Query(id: count, query: app.layer_count()) |n| {
                Text(content: tr! { "en" => "{n}"; n: n })
            }
        }
    }
}

fn main() {
    let engine = WorkspaceEngine {
        state: workspace::State {
            title: "Draft".into(),
            brush: workspace::Brush {
                tool: workspace::ToolKind::Pen,
                size: 1.5,
            },
            layers: 1,
            zoom: 1.0,
        },
        next_id: 1,
    };
    let _session = workspace::SessionState::from_state(&engine.state);
    let _adapter = workspace::Adapter(engine);
    let desc = workspace::descriptor();
    assert_eq!(desc.commands.len(), 4);
    assert_eq!(desc.events.len(), 2);
    let _ = workspace::current_state();
    let _ = workspace::calls::add_layer;
}
