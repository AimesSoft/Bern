use super::*;
use quote::quote;

#[test]
fn media_source_used_only_by_an_event_is_registered() {
    let items = parse_source_file(
        r#"
        #[bern::protocol(namespace = "downloads", version = 1)]
        pub mod downloads {
            #[state]
            pub struct State { pub count: i64 }
            #[commands]
            pub trait Commands { fn play(&mut self) -> Result<(), CommandError>; }
            #[events]
            pub trait Events { fn playing(&self, source: MediaSource); }
        }
    "#,
    )
    .unwrap();
    let descriptor = lower::protocol_descriptor(&items.protocols[0].1).unwrap();
    assert!(descriptor.types.record_def("MediaSource").is_some());
    assert_eq!(
        descriptor.events[0].params[0].ty,
        bern_protocol::Type::Record {
            name: "MediaSource".into()
        }
    );
}

#[test]
fn parses_elements_templates_conditions_and_actions() {
    let body = parse_ui(quote! {
        Column(gap: 12) {
            Text(content: tr! { "zh-Hans" => "音量 {value}", "en" => "Volume {value}"; value: app.volume })
            List(items: app.items, key: id) |item| {
                Label(title: item.kind, icon: "star")
            }
            if draft.page == Page::Text && !draft.compact {
                Divider
            } else {
                Spacer
            }
            if let Some(action) = app.last_action {
                Text(content: action)
            }
            match draft.page {
                Page::Text => { text_page(app: app) }
                Route::Item { id } => { item_detail(id: id) }
                _ => { Spacer }
            }
            Button(id: save, label: tr! { "en" => "Save" }) => app.record(Action::Primary)
            Slider(id: volume, value: draft.volume, min: 0.0, max: 100.0) => app.set_volume(draft.volume)
        }
    })
    .unwrap();
    assert_eq!(body.nodes.len(), 1);
    let Node::Element(column) = &body.nodes[0] else {
        panic!()
    };
    let children = column.children.as_ref().unwrap();
    assert_eq!(children.len(), 7);
    let Node::Element(list) = &children[1] else {
        panic!()
    };
    assert_eq!(list.template.as_ref().unwrap(), "item");
    let Node::Element(button) = &children[5] else {
        panic!()
    };
    let action = button.action.as_ref().unwrap();
    assert_eq!(action.receiver_path(), "app");
    assert_eq!(action.method, "record");
    assert!(matches!(action.args[0], Expr::Variant(_)));
    let Node::Element(text) = &children[0] else {
        panic!()
    };
    let Expr::Tr(tr) = &text.prop("content").unwrap().value else {
        panic!()
    };
    assert_eq!(tr.entries.len(), 2);
    assert_eq!(tr.args[0].name, "value");
}

#[test]
fn rejects_callbacks_calls_assignment_and_loops() {
    for (tokens, needle) in [
        (
            quote! { Button(label: tr!{"en" => "A"}) => |x| save(x) },
            "arbitrary callbacks",
        ),
        (
            quote! { Text(content: format(app.name)) },
            "calls are not allowed",
        ),
        (
            quote! { Text(content: app.name()) },
            "calls are not allowed",
        ),
        (
            quote! { Button(label: tr!{"en" => "A"}) => app.count = 1 },
            "direct assignment",
        ),
        (
            quote! { for item in app.items { Text(content: item) } },
            "`for` loops",
        ),
        (quote! { Text(content: format!("x")) }, "only `tr!`"),
        (
            quote! { Button(label: tr!{"en" => "A"}) => save() },
            "typed client",
        ),
        (
            quote! { Text(content: app.a == app.b == app.c) },
            "cannot be chained",
        ),
        (quote! { Spacer(min: 1e999) }, "out of range for f64"),
    ] {
        let error = parse_ui(tokens).unwrap_err().to_string();
        assert!(error.contains(needle), "{error} should mention {needle}");
    }
}

#[test]
fn operator_precedence_matches_rust() {
    let body = parse_ui(quote! { Text(content: a || b && c == d) }).unwrap();
    let Node::Element(element) = &body.nodes[0] else {
        panic!()
    };
    let Expr::Binary { op, rhs, .. } = &element.props[0].value else {
        panic!()
    };
    assert_eq!(*op, BinaryOp::Or);
    let Expr::Binary { op, .. } = &**rhs else {
        panic!()
    };
    assert_eq!(*op, BinaryOp::And);
}

#[test]
fn collects_protocol_session_values_and_components() {
    let source = r#"
        use bern::prelude::*;

        #[bern::protocol(namespace = "showcase", version = 1)]
        pub mod showcase {
            use bern::prelude::*;

            #[value]
            pub enum Action {
                #[label(tr! { "zh-Hans" => "主要", "en" => "Primary" })]
                Primary,
                Secondary,
            }

            #[state]
            pub struct State {
                /// Most recent action
                pub last_action: Option<Action>,
                pub volume: f64,
            }

            #[commands]
            pub trait Commands {
                /// Record an action
                #[errors("busy")]
                fn record(&mut self, action: Action) -> Result<(), CommandError>;
                #[idempotent]
                fn set_volume(&mut self, value: f64) -> Result<(), CommandError>;
            }
        }

        #[bern::session]
        pub struct Draft {
            #[initial(50.0)]
            pub volume: f64,
            pub name: String,
        }

        mod pages {
            #[component]
            pub fn page(app: showcase::Client, #[session] draft: Draft) -> impl View {
                ui! {
                    Text(content: draft.name)
                }
            }
        }
    "#;
    let items = parse_source_file(source).unwrap();
    assert_eq!(items.protocols.len(), 1);
    let protocol = &items.protocols[0].1;
    assert_eq!(protocol.args.namespace, "showcase");
    assert_eq!(protocol.state.fields.len(), 2);
    assert_eq!(protocol.state.fields[0].doc, "Most recent action");
    assert_eq!(protocol.commands.len(), 1);
    assert_eq!(protocol.commands[0].methods.len(), 2);
    assert_eq!(protocol.commands[0].methods[0].errors, vec!["busy"]);
    assert!(protocol.commands[0].methods[1].idempotent);
    let ValueKind::Enum(variants) = &protocol.values[0].kind else {
        panic!()
    };
    assert!(variants[0].label.is_some());
    assert_eq!(items.sessions.len(), 1);
    assert!(items.sessions[0].1.fields[0].initial.is_some());
    assert_eq!(items.components.len(), 1);
    assert_eq!(items.components[0].0, vec!["pages"]);
    assert_eq!(items.components[0].1.params[1].kind, ParamKind::Session);
}

#[test]
fn rejects_unsupported_types_and_conditional_items() {
    let error = parse_source_file(
        r#"
        #[bern::session]
        pub struct Draft { pub count: i32 }
    "#,
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("use `i64`"), "{error}");
    let error = parse_source_file(
        r#"
        #[cfg(feature = "x")]
        #[bern::value]
        pub enum Mode { A }
    "#,
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("conditional compilation"), "{error}");
    let error = parse_source_file(
        r#"
        #[component]
        fn page() -> impl View { let x = 1; ui! { Spacer } }
    "#,
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("exactly one `ui!"), "{error}");
}

#[test]
fn names_convert_between_cases() {
    assert_eq!(pascal_case("main_window"), "MainWindow");
    assert_eq!(camel_case("last_action"), "lastAction");
}

const QUERY_PROTOCOL: &str = r#"
    #[bern::protocol(namespace = "library", version = 1)]
    pub mod library {
        use bern::prelude::*;

        #[value]
        pub struct Item { pub id: i64, pub title: String }

        #[state]
        pub struct State { pub items: Vec<Item> }

        #[commands]
        pub trait Commands {
            fn add(&mut self, title: String) -> Result<i64, CommandError>;
        }

        #[queries]
        pub trait Queries {
            /// Items whose title contains `text`
            #[reads(items)]
            #[errors("invalid_search")]
            fn search(&self, text: String, answer: Answer<Vec<Item>>);
        }
    }
"#;

#[test]
fn queries_lower_after_commands_as_read_only_overlapping_operations() {
    let items = parse_source_file(QUERY_PROTOCOL).unwrap();
    let protocol = &items.protocols[0].1;
    let queries = &protocol.queries[0];
    assert_eq!(queries.methods[0].name, "search");
    assert_eq!(queries.methods[0].reads[0], "items");
    let descriptor = lower::protocol_descriptor(protocol).unwrap();
    assert_eq!(descriptor.commands.len(), 2);
    let (index, search) = descriptor.command("library.search").unwrap();
    assert_eq!(index, 1);
    assert!(search.is_query());
    assert_eq!(search.doc, "Items whose title contains `text`");
    assert_eq!(search.params[0].name, "text");
    assert_eq!(
        search.result,
        bern_protocol::Type::list(bern_protocol::Type::Record {
            name: "Item".into()
        })
    );
    assert_eq!(search.reads, vec!["items"]);
    assert_eq!(search.errors, vec!["invalid_search"]);
    assert_eq!(
        search.policy.concurrency,
        bern_protocol::Concurrency::Overlapping
    );
    assert!(search.policy.cancellable);
    assert_eq!(search.external.cli, vec!["library", "search"]);
}

#[test]
fn query_declarations_must_read_and_answer_through_answer() {
    for (from, to, needle) in [
        (
            "fn search(&self",
            "fn search(&mut self",
            "a query takes `&self`",
        ),
        (
            ", answer: Answer<Vec<Item>>);",
            ") -> Vec<Item>;",
            "answers through its last parameter",
        ),
        (
            "answer: Answer<Vec<Item>>);",
            "answer: Answer<Vec<Item>>) -> bool;",
            "returns nothing",
        ),
        (
            "#[reads(items)]",
            "#[reads(count)]",
            "`count` is not a field",
        ),
        (
            "#[reads(items)]",
            "#[idempotent]",
            "not supported on queries",
        ),
    ] {
        let source = QUERY_PROTOCOL.replace(from, to);
        let result = parse_source_file(&source)
            .and_then(|items| lower::protocol_descriptor(&items.protocols[0].1).map(|_| ()));
        let error = result.unwrap_err().to_string();
        assert!(error.contains(needle), "{to}: {error}");
    }
}

#[test]
fn only_the_query_property_holds_a_call() {
    let body = parse_ui(quote! {
        Query(id: results, query: app.search(draft.text, 3)) |items| { Spacer }
    })
    .unwrap();
    let Node::Element(element) = &body.nodes[0] else {
        panic!()
    };
    let Expr::Query(call) = &element.prop("query").unwrap().value else {
        panic!()
    };
    assert_eq!(call.receiver_path(), "app");
    assert_eq!(call.method, "search");
    assert_eq!(call.args.len(), 2);
    // A component argument named `query` is still a plain binding.
    let body = parse_ui(quote! { page(query: draft.query) }).unwrap();
    let Node::Component(call) = &body.nodes[0] else {
        panic!()
    };
    assert!(matches!(call.args[0].value, Expr::Path(_)));
    for (tokens, needle) in [
        (
            quote! { Text(content: app.search(draft.text)) },
            "calls are not allowed",
        ),
        (
            quote! { Query(id: results, query: search(draft.text)) |items| { Spacer } },
            "called on a typed client",
        ),
    ] {
        let error = parse_ui(tokens).unwrap_err().to_string();
        assert!(error.contains(needle), "{error}");
    }
}

#[test]
fn component_arguments_accept_each_flag_once() {
    let args = parse_component_args(quote!(cached, features = Page)).unwrap();
    assert!(args.cached);
    assert!(args.features.unwrap().is_ident("Page"));
    let args = parse_component_args(quote!(features = Page, cached)).unwrap();
    assert!(args.cached && args.features.is_some());
    assert!(parse_component_args(quote!()).unwrap().features.is_none());

    let error = |tokens| parse_component_args(tokens).unwrap_err().to_string();
    assert_eq!(error(quote!(cached, cached)), "duplicate `cached` argument");
    assert_eq!(
        error(quote!(features = Page, features = Other)),
        "duplicate `features` argument"
    );
    assert_eq!(
        error(quote!(features = Page, cached, features = Page)),
        "duplicate `features` argument"
    );
    assert_eq!(
        error(quote!(feature = Page)),
        "expected `cached` or `features = FeaturesEnum`"
    );
}

#[test]
fn a_cached_component_body_is_one_stack_without_under_bars() {
    let parse = |args: proc_macro2::TokenStream, body: proc_macro2::TokenStream| {
        let func: syn::ItemFn = syn::parse2(quote! {
            fn page() -> impl View { ui! { #body } }
        })
        .unwrap();
        parse_component_with(func, parse_component_args(args).unwrap())
    };
    assert!(
        parse(quote!(cached), quote!(Stack { Spacer }))
            .unwrap()
            .cached
    );
    assert!(
        parse(quote!(cached), quote!(Stack(width: 10) { Spacer }))
            .unwrap()
            .cached
    );
    // Without `cached` any root stays allowed.
    assert!(!parse(quote!(), quote!(Column { Spacer })).unwrap().cached);

    let error =
        |body: proc_macro2::TokenStream| parse(quote!(cached), body).unwrap_err().to_string();
    for body in [quote!(Column { Spacer }), quote!(child())] {
        let message = error(body);
        assert!(
            message.contains("needs the body to be one `Stack { … }`"),
            "{message}"
        );
    }
    assert!(
        error(quote!(Stack(under_bars: true) { Spacer }))
            .contains("cannot cache a `Stack` with `under_bars`")
    );
}

fn write_temp_tree(name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let root = std::env::temp_dir().join(format!(
        "bern-syntax-multi-{name}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&root);
    for (rel, content) in files {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, content).unwrap();
    }
    root
}

#[test]
fn multi_file_protocol_and_multiple_traits_match_single_file_descriptor() {
    let single_source = r#"
        #[bern::protocol(namespace = "workspace", version = 1)]
        pub mod workspace {
            use bern::prelude::*;

            #[value]
            pub enum Tool {
                #[label(tr! { "en" => "Pen", "ja" => "ペン" })]
                Pen,
                #[label(tr! { "en" => "Eraser", "ja" => "消しゴム" })]
                Eraser,
            }

            #[value]
            pub struct Brush {
                pub tool: Tool,
                pub size: f64,
            }

            #[state]
            pub struct State {
                pub brush: Brush,
                pub layers: i64,
            }

            #[commands]
            pub trait Commands {
                fn set_brush(&mut self, brush: Brush) -> Result<(), CommandError>;
                fn add_layer(&mut self, name: String) -> Result<i64, CommandError>;
            }

            #[queries]
            pub trait Queries {
                #[reads(brush)]
                fn current_tool(&self, answer: Answer<Tool>);
                #[reads(layers)]
                fn layer_count(&self, answer: Answer<i64>);
            }

            #[events]
            pub trait Events {
                fn layer_added(&self, id: i64);
                fn brush_changed(&self, brush: Brush);
            }
        }
    "#;
    let single =
        lower::protocol_descriptor(&parse_source_file(single_source).unwrap().protocols[0].1)
            .unwrap();

    let dir = write_temp_tree(
        "parity",
        &[
            (
                "src/lib.rs",
                r#"
                #[bern::protocol(namespace = "workspace", version = 1)]
                pub mod workspace {
                    use bern::prelude::*;

                    mod types;
                    pub use types::*;

                    mod state;
                    pub use state::*;

                    pub mod commands;
                    pub use commands::*;

                    #[path = "custom_queries.rs"]
                    mod queries;
                    pub use queries::*;

                    mod inline_events {
                        use super::Brush;

                        #[events]
                        pub trait CanvasEvents {
                            fn brush_changed(&self, brush: Brush);
                        }
                    }

                    #[cfg(feature = "bern-module-extra")]
                    mod extra;
                }
                "#,
            ),
            (
                "src/workspace/types.rs",
                r#"
                use bern::prelude::*;

                #[value]
                pub enum Tool {
                    #[label(tr! { "en" => "Pen", "ja" => "ペン" })]
                    Pen,
                    #[label(tr! { "en" => "Eraser", "ja" => "消しゴム" })]
                    Eraser,
                }

                mod geometry;
                pub use geometry::*;
                "#,
            ),
            (
                "src/workspace/types/geometry.rs",
                r#"
                use super::Tool;

                #[value]
                pub struct Brush {
                    pub tool: Tool,
                    pub size: f64,
                }
                "#,
            ),
            (
                "src/workspace/state.rs",
                r#"
                use super::types::geometry::Brush;

                #[state]
                pub struct State {
                    pub brush: Brush,
                    pub layers: i64,
                }
                "#,
            ),
            (
                "src/workspace/commands/mod.rs",
                r#"
                pub mod canvas;
                pub mod layers;
                pub use canvas::*;
                pub use layers::*;
                "#,
            ),
            (
                "src/workspace/commands/canvas.rs",
                r#"
                use bern::prelude::*;

                #[commands]
                pub trait CanvasCommands {
                    fn set_brush(&mut self, brush: super::super::types::geometry::Brush) -> Result<(), CommandError>;
                }
                "#,
            ),
            (
                "src/workspace/commands/layers.rs",
                r#"
                use bern::prelude::*;

                #[commands]
                pub trait LayerCommands {
                    fn add_layer(&mut self, name: String) -> Result<i64, CommandError>;
                }

                #[events]
                pub trait LayerEvents {
                    fn layer_added(&self, id: i64);
                }
                "#,
            ),
            (
                "src/workspace/custom_queries.rs",
                r#"
                use bern::prelude::*;
                use super::Tool;

                #[queries]
                pub trait CanvasQueries {
                    #[reads(brush)]
                    fn current_tool(&self, answer: Answer<Tool>);
                }

                #[queries]
                pub trait LayerQueries {
                    #[reads(layers)]
                    fn layer_count(&self, answer: Answer<i64>);
                }
                "#,
            ),
            (
                "src/workspace/extra.rs",
                r#"
                use bern::prelude::*;

                #[commands]
                pub trait ExtraCommands {
                    fn extra_action(&mut self) -> Result<(), CommandError>;
                }
                "#,
            ),
        ],
    );

    let lib_rs = dir.join("src/lib.rs");
    let text = std::fs::read_to_string(&lib_rs).unwrap();

    // With `extra` disabled, `extra.rs` is not loaded and descriptor matches single-file exactly.
    let disabled = build::Modules(std::collections::BTreeMap::from([("extra".into(), false)]));
    let items = parse_source_file_at(&lib_rs, &text, &disabled).unwrap();
    let proto = &items.protocols[0].1;
    assert_eq!(proto.commands.len(), 2);
    assert_eq!(proto.queries.len(), 2);
    assert_eq!(proto.events.len(), 2);
    assert_eq!(proto.loaded_files.len(), 7);
    assert!(!proto.loaded_files.iter().any(|p| p.ends_with("extra.rs")));

    let multi =
        lower::protocol_descriptor_with_files(proto, &bern_protocol::TypeTable::default()).unwrap();
    assert_eq!(multi, single);
    assert_eq!(multi.fingerprint(), single.fingerprint());

    // With `extra` enabled, `extra.rs` is loaded and merged in order.
    let enabled = build::Modules(std::collections::BTreeMap::from([("extra".into(), true)]));
    let items_enabled = parse_source_file_at(&lib_rs, &text, &enabled).unwrap();
    let proto_enabled = &items_enabled.protocols[0].1;
    assert_eq!(proto_enabled.commands.len(), 3);
    assert!(
        proto_enabled
            .loaded_files
            .iter()
            .any(|p| p.ends_with("extra.rs"))
    );
    let desc_enabled = lower::protocol_descriptor(proto_enabled).unwrap();
    assert!(desc_enabled.command("workspace.extra_action").is_some());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn multi_file_protocol_rejects_duplicates_cycles_escapes_and_reports_subfile() {
    // 1. Duplicate command across submodules points to the offending subfile.
    let dup_dir = write_temp_tree(
        "dup-cmd",
        &[
            (
                "src/lib.rs",
                r#"
                #[bern::protocol(namespace = "editor", version = 1)]
                pub mod editor {
                    mod a;
                    mod b;
                }
                "#,
            ),
            (
                "src/editor/a.rs",
                r#"
                #[state]
                pub struct State { pub count: i64 }
                #[commands]
                pub trait First {
                    fn reset(&mut self) -> Result<(), CommandError>;
                }
                "#,
            ),
            (
                "src/editor/b.rs",
                r#"
                #[commands]
                pub trait Second {
                    fn reset(&mut self) -> Result<(), CommandError>;
                }
                "#,
            ),
        ],
    );
    let lib = dup_dir.join("src/lib.rs");
    let err = parse_source_file_at(
        &lib,
        &std::fs::read_to_string(&lib).unwrap(),
        &build::Modules::default(),
    )
    .unwrap_err();
    assert!(
        err.error
            .to_string()
            .contains("command `reset` is declared more than once"),
        "{}",
        err.error
    );
    assert!(
        err.path.as_ref().is_some_and(|p| p.ends_with("b.rs")),
        "{:?}",
        err.path
    );
    let _ = std::fs::remove_dir_all(&dup_dir);

    // 2. Command/query name collision & duplicate event name & duplicate state.
    let collision = parse_source_file(
        r#"
        #[bern::protocol(namespace = "editor", version = 1)]
        pub mod editor {
            #[state]
            pub struct State { pub count: i64 }
            #[commands]
            pub trait Commands { fn find(&mut self) -> Result<(), CommandError>; }
            #[queries]
            pub trait Queries { fn find(&self, answer: Answer<i64>); }
        }
        "#,
    )
    .unwrap_err()
    .to_string();
    assert!(
        collision.contains("both a command and a query"),
        "{collision}"
    );

    let dup_event = parse_source_file(
        r#"
        #[bern::protocol(namespace = "editor", version = 1)]
        pub mod editor {
            #[state]
            pub struct State { pub count: i64 }
            #[commands]
            pub trait Commands { fn bump(&mut self) -> Result<(), CommandError>; }
            #[events]
            pub trait EventsA { fn changed(&self); }
            #[events]
            pub trait EventsB { fn changed(&self); }
        }
        "#,
    )
    .unwrap_err()
    .to_string();
    assert!(
        dup_event.contains("event `changed` is declared more than once"),
        "{dup_event}"
    );

    // 3. Circular module inclusion.
    let cycle_dir = write_temp_tree(
        "cycle",
        &[
            (
                "src/lib.rs",
                r#"
                #[bern::protocol(namespace = "editor", version = 1)]
                pub mod editor {
                    mod a;
                }
                "#,
            ),
            (
                "src/editor/a.rs",
                r#"
                #[path = "../b.rs"]
                mod b;
                "#,
            ),
            (
                "src/editor/b.rs",
                r#"
                #[path = "a.rs"]
                mod a;
                "#,
            ),
        ],
    );
    let lib = cycle_dir.join("src/lib.rs");
    let err = parse_source_file_at(
        &lib,
        &std::fs::read_to_string(&lib).unwrap(),
        &build::Modules::default(),
    )
    .unwrap_err();
    assert!(
        err.error.to_string().contains("circular module inclusion"),
        "{}",
        err.error
    );
    let _ = std::fs::remove_dir_all(&cycle_dir);

    // 4. Escaping `#[path = "..."]` and absolute `#[path = "..."]`.
    let escape_dir = write_temp_tree(
        "escape",
        &[
            ("outside.rs", "pub struct Secret;"),
            (
                "src/lib.rs",
                r#"
                #[bern::protocol(namespace = "editor", version = 1)]
                pub mod editor {
                    #[path = "../../outside.rs"]
                    mod secret;
                }
                "#,
            ),
        ],
    );
    let lib = escape_dir.join("src/lib.rs");
    let err = parse_source_file_at(
        &lib,
        &std::fs::read_to_string(&lib).unwrap(),
        &build::Modules::default(),
    )
    .unwrap_err();
    assert!(
        err.error
            .to_string()
            .contains("escapes the protocol source directory"),
        "{}",
        err.error
    );

    let abs_err = parse_source_file_at(
        &lib,
        r#"
        #[bern::protocol(namespace = "editor", version = 1)]
        pub mod editor {
            #[path = "/etc/passwd"]
            mod secret;
        }
        "#,
        &build::Modules::default(),
    )
    .unwrap_err();
    assert!(
        abs_err
            .error
            .to_string()
            .contains("must be a relative path"),
        "{}",
        abs_err.error
    );
    let _ = std::fs::remove_dir_all(&escape_dir);

    // 5. Missing submodule file and ambiguous submodule (both `sub.rs` and `sub/mod.rs`).
    let ambig_dir = write_temp_tree(
        "ambig",
        &[
            (
                "src/lib.rs",
                r#"
                #[bern::protocol(namespace = "editor", version = 1)]
                pub mod editor {
                    mod both;
                }
                "#,
            ),
            ("src/editor/both.rs", ""),
            ("src/editor/both/mod.rs", ""),
        ],
    );
    let lib = ambig_dir.join("src/lib.rs");
    let err = parse_source_file_at(
        &lib,
        &std::fs::read_to_string(&lib).unwrap(),
        &build::Modules::default(),
    )
    .unwrap_err();
    assert!(
        err.error.to_string().contains("found at both"),
        "{}",
        err.error
    );
    let _ = std::fs::remove_dir_all(&ambig_dir);
}
