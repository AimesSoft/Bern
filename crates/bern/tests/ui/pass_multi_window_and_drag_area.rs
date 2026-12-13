#[bern::protocol(namespace = "demo", version = 1)]
pub mod demo {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub auto_hide: bool,
        #[content]
        pub active_key: String,
    }

    #[commands]
    pub trait Commands {
        fn ping(&mut self) -> Result<(), CommandError>;
    }
}

use bern::prelude::*;

#[component]
fn app(app: demo::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Main" }, initial: open) {
                main_view(app: app, windows: windows)
            }
            Window(
                id: tool,
                title: tr! { "en" => "Tool" },
                initial: closed,
                chrome: borderless,
                hide_on_deactivate: app.auto_hide,
                multi: true
            ) {
                tool_view(windows: windows)
            }
        }
    }
}

#[component]
fn main_view(app: demo::Client, windows: AppWindows) -> impl View {
    ui! {
        Column {
            Button(id: open_keyed, label: tr! { "en" => "Open" }) => windows.tool.open(app.active_key)
            Button(id: activate_keyed, label: tr! { "en" => "Activate" }) => windows.tool.activate("inspector")
            Button(id: fs_keyed, label: tr! { "en" => "Fullscreen" }) => windows.tool.toggle_fullscreen("inspector")
            Button(id: activate_main, label: tr! { "en" => "Main" }) => windows.main.activate()
        }
    }
}

#[component]
fn tool_view(windows: AppWindows) -> impl View {
    ui! {
        WindowDragArea {
            Row {
                Text(content: window.key)
                Button(id: close_self, label: tr! { "en" => "Close" }) => windows.tool.close(window.key)
            }
        }
    }
}

fn main() {}
