use super::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Display fields returned by the provider for one chat completion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelDelta<'a> {
    Text(&'a str),
    Reasoning(&'a str),
    /// Provider-executed tool progress (never a request for local execution).
    WebCall {
        call: &'a Value,
        finished: bool,
    },
    UrlCitation(&'a Value),
    ReasoningStepDone,
}

pub type ModelDeltaSink = Arc<dyn Fn(ModelDelta<'_>) + Send + Sync>;

pub trait ModelClient: Send + Sync {
    fn complete(
        &self,
        account: Account,
        request: Value,
        cancel: Cancel,
        text: TextSink,
    ) -> Task<'_, Result<Value>>;

    /// Override to stream the provider's reasoning field as well as reply text.
    fn complete_stream(
        &self,
        account: Account,
        request: Value,
        cancel: Cancel,
        sink: ModelDeltaSink,
    ) -> Task<'_, Result<Value>> {
        self.complete(
            account,
            request,
            cancel,
            Arc::new(move |s| sink(ModelDelta::Text(s))),
        )
    }
}
pub struct OpenAiCompatible;
impl ModelClient for OpenAiCompatible {
    fn complete(
        &self,
        account: Account,
        request: Value,
        cancel: Cancel,
        text: TextSink,
    ) -> Task<'_, Result<Value>> {
        self.complete_stream(
            account,
            request,
            cancel,
            Arc::new(move |delta| {
                if let ModelDelta::Text(s) = delta {
                    text(s);
                }
            }),
        )
    }

    fn complete_stream(
        &self,
        account: Account,
        request: Value,
        cancel: Cancel,
        sink: ModelDeltaSink,
    ) -> Task<'_, Result<Value>> {
        Box::pin(transport(
            HttpRequest::chat(account, request),
            cancel,
            Some(sink),
        ))
    }
}
/// Classifies HTTP status mapping and timeout behavior across platform transports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HttpKind {
    Provider,
    PageFetch,
    PeerRpc,
}

/// Platform transports share the same request and HTTP error classification.
pub(crate) struct HttpRequest {
    kind: HttpKind,
    url: String,
    headers: Vec<(&'static str, String)>,
    body: Option<String>,
}
impl HttpRequest {
    fn chat(account: Account, request: Value) -> Self {
        let mut headers = vec![
            ("Accept", "text/event-stream, application/json".into()),
            ("Content-Type", "application/json".into()),
        ];
        if let Some(key) = account.api_key {
            headers.push(("Authorization", format!("Bearer {key}")));
        }
        Self {
            kind: HttpKind::Provider,
            url: format!("{}/chat/completions", account.base_url),
            headers,
            body: Some(request.to_string()),
        }
    }
    #[cfg(any(target_vendor = "apple", target_os = "android", target_arch = "wasm32"))]
    fn method(&self) -> &'static str {
        if self.body.is_some() { "POST" } else { "GET" }
    }
}
/// All credentials stay on the fixed official origin. The target page is a JSON argument.
pub(crate) async fn deepseek_lookup(
    account: &Account,
    search: bool,
    input: &str,
    cancel: Cancel,
) -> Result<Value> {
    let key = account
        .api_key
        .as_deref()
        .ok_or_else(|| Error::new("authentication", "DeepSeek requires an API key"))?;
    let (endpoint, body) = if search {
        (
            "search",
            json!({"query":input,"count":4,"need_content":false}),
        )
    } else {
        ("fetch", json!({"url":input}))
    };
    let request = HttpRequest {
        kind: if search {
            HttpKind::Provider
        } else {
            HttpKind::PageFetch
        },
        url: format!("https://api.deepseek.com/v1/tools/{endpoint}"),
        headers: vec![
            ("Accept", "application/json".into()),
            ("Content-Type", "application/json".into()),
            ("Authorization", format!("Bearer {key}")),
        ],
        body: Some(body.to_string()),
    };
    let response = transport(request, cancel, None).await?;
    if !search {
        let content = response["content"].as_str().ok_or_else(protocol)?;
        return Ok(
            json!([{"url":input,"title":response["title"],"content":content.chars().take(4000).collect::<String>()}]),
        );
    }
    let results = response["results"].as_array().ok_or_else(protocol)?;
    let rows: Vec<_> = results
        .iter()
        .filter(|row| row["url"].as_str().is_some_and(crate::web::public_url))
        .take(4)
        .map(|row| {
            let summary = row["summary"]
                .as_str()
                .filter(|s| !s.is_empty())
                .or_else(|| row["snippet"].as_str())
                .unwrap_or_default();
            json!({
                "url": row["url"], "title": row["title"], "date": row["date"],
                "summary": summary.chars().take(700).collect::<String>()
            })
        })
        .collect();
    Ok(json!(rows))
}
pub(crate) async fn web_json(url: String, cancel: Cancel) -> Result<Value> {
    transport(
        HttpRequest {
            kind: HttpKind::Provider,
            url,
            headers: vec![("Accept", "application/json".into())],
            body: None,
        },
        cancel,
        None,
    )
    .await
}
pub(crate) async fn peer_json(
    url: String,
    token: &str,
    body: Option<String>,
    cancel: Cancel,
) -> Result<Value> {
    let mut headers = vec![("Accept", "application/json".into())];
    if body.is_some() {
        headers.push(("Content-Type", "application/json".into()));
    }
    let token = token.trim();
    if !token.is_empty() {
        headers.push(("Authorization", format!("Bearer {token}")));
    }
    transport(
        HttpRequest {
            kind: HttpKind::PeerRpc,
            url,
            headers,
            body,
        },
        cancel,
        None,
    )
    .await
}
const MAX_REPLY: usize = 1024 * 1024;
/// Raw SSE streams wrap every token in ~200–300 bytes of JSON framing, so their
/// wire byte budget must be separated from the decoded message payload budget.
const MAX_STREAM_CONTENT: usize = 4 * 1024 * 1024;
const MAX_STREAM_WIRE: usize = 64 * 1024 * 1024;
fn response_limit() -> Error {
    Error::new("response_limit", "Provider response exceeds 1 MiB")
}
fn stream_limit() -> Error {
    Error::new("response_limit", "Provider stream exceeds size limit")
}
fn is_event_stream(content_type: &str) -> bool {
    let mime = content_type.split(';').next().unwrap_or("").trim();
    mime.eq_ignore_ascii_case("text/event-stream")
}
fn protocol() -> Error {
    Error::new("invalid_response", "Invalid or incomplete chat completion")
}
fn status_for(n: u16, kind: HttpKind) -> Result<()> {
    if (200..300).contains(&n) {
        return Ok(());
    }
    if kind == HttpKind::PeerRpc {
        let code = match n {
            400 => "invalid_arguments",
            401 => "unauthorized",
            403 => "permission_denied",
            404 => "not_found",
            408 | 504 => "peer_timeout",
            413 => "payload_too_large",
            _ => "peer_error",
        };
        return Err(Error::new(code, format!("Peer returned HTTP {n}")));
    }
    let page_fetch = kind == HttpKind::PageFetch;
    let code = match n {
        403 if page_fetch => "page_access_denied",
        404 if page_fetch => "page_unavailable",
        402 => "insufficient_balance",
        401 | 403 => "authentication",
        404 => "model_or_endpoint",
        429 => "rate_limited",
        _ => "provider_error",
    };
    Err(Error::new(code, format!("Provider returned HTTP {n}")))
}
#[cfg(test)]
fn status(n: u16, page_fetch: bool) -> Result<()> {
    status_for(
        n,
        if page_fetch {
            HttpKind::PageFetch
        } else {
            HttpKind::Provider
        },
    )
}
#[derive(Default)]
struct Call {
    id: String,
    name: String,
    args: String,
}
struct Decoder {
    stream: bool,
    bytes: Vec<u8>,
    event: String,
    size: usize,
    content: String,
    reasoning_content: Option<String>,
    server_calls: Option<Value>,
    web_actions: BTreeMap<String, Value>,
    completed_web: std::collections::BTreeSet<String>,
    annotations: Option<Value>,
    calls: BTreeMap<u64, Call>,
    finished: bool,
    done: bool,
    sink: Option<ModelDeltaSink>,
}
impl Decoder {
    fn new(content_type: &str, sink: Option<ModelDeltaSink>) -> Self {
        Self {
            stream: sink.is_some() && is_event_stream(content_type),
            bytes: Vec::new(),
            event: String::new(),
            size: 0,
            content: String::new(),
            reasoning_content: None,
            server_calls: None,
            web_actions: BTreeMap::new(),
            completed_web: Default::default(),
            annotations: None,
            calls: BTreeMap::new(),
            finished: false,
            done: false,
            sink,
        }
    }
    fn decoded_bytes(&self) -> usize {
        let mut total = self.content.len();
        if let Some(reasoning) = &self.reasoning_content {
            total = total.saturating_add(reasoning.len());
        }
        for call in self.calls.values() {
            total = total
                .saturating_add(call.id.len())
                .saturating_add(call.name.len())
                .saturating_add(call.args.len());
        }
        total
    }
    fn feed(&mut self, chunk: &[u8]) -> Result<()> {
        self.size = self.size.saturating_add(chunk.len());
        if !self.stream {
            if self.size > MAX_REPLY {
                return Err(response_limit());
            }
            self.bytes.extend_from_slice(chunk);
            return Ok(());
        }
        if self.size > MAX_STREAM_WIRE {
            return Err(stream_limit());
        }
        for &b in chunk {
            if b == b'\n' {
                self.line()?
            } else {
                if self.bytes.len() >= MAX_REPLY {
                    return Err(stream_limit());
                }
                self.bytes.push(b)
            }
        }
        Ok(())
    }
    fn line(&mut self) -> Result<()> {
        let bytes = std::mem::take(&mut self.bytes);
        let line = std::str::from_utf8(&bytes)
            .map_err(|_| protocol())?
            .trim_end_matches('\r');
        if line.is_empty() {
            return self.event();
        }
        if let Some(data) = line.strip_prefix("data:") {
            let part = data.strip_prefix(' ').unwrap_or(data);
            if self
                .event
                .len()
                .saturating_add(part.len())
                .saturating_add(1)
                > MAX_REPLY
            {
                return Err(stream_limit());
            }
            self.event.push_str(part);
            self.event.push('\n')
        }
        Ok(())
    }
    fn web_call(&mut self, call: &Value, finished: bool) {
        let (Some(sink), Some(id)) = (&self.sink, call["id"].as_str()) else {
            return;
        };
        if finished {
            if self.completed_web.contains(id) {
                return;
            }
            let action = self.web_actions.remove(id);
            if call["action"]["type"].is_string() {
                sink(ModelDelta::WebCall { call, finished });
            } else if let Some(action) = action {
                let mut completed = call.clone();
                completed["action"] = action;
                sink(ModelDelta::WebCall {
                    call: &completed,
                    finished,
                });
            } else {
                return;
            }
            self.completed_web.insert(id.to_owned());
        } else if call["action"]["type"].is_string() {
            self.web_actions
                .insert(id.to_owned(), call["action"].clone());
            sink(ModelDelta::WebCall { call, finished });
        }
    }
    fn event(&mut self) -> Result<()> {
        let event = std::mem::take(&mut self.event);
        let data = event.trim();
        if data.is_empty() {
            return Ok(());
        }
        if data == "[DONE]" {
            self.done = true;
            return Ok(());
        }
        let v: Value = serde_json::from_str(data).map_err(|_| protocol())?;
        if let Some(err) = v.get("error").filter(|e| !e.is_null()) {
            let detail = err["message"]
                .as_str()
                .or_else(|| err.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| &s[..s.floor_char_boundary(256)])
                .unwrap_or("Provider interrupted the stream");
            return Err(Error::new("provider_error", detail));
        }
        let Some(c) = v["choices"].get(0) else {
            return Ok(());
        };
        let d = &c["delta"];
        // Some compatible providers require this field to be replayed with tool history.
        if let Some(part) = d["reasoning_content"].as_str() {
            if let Some(sink) = &self.sink
                && !part.is_empty()
            {
                sink(ModelDelta::Reasoning(part));
            }
            self.reasoning_content
                .get_or_insert_with(String::new)
                .push_str(part);
        }
        if let Some(s) = d["content"].as_str() {
            self.content.push_str(s);
            if let Some(sink) = &self.sink {
                sink(ModelDelta::Text(s))
            }
        }
        let event = &c["server_tool_event"];
        match event["type"].as_str() {
            Some("step_reasoning_done") => {
                // The final message carries only the last step at top level.
                self.reasoning_content = None;
                if let Some(sink) = &self.sink {
                    sink(ModelDelta::ReasoningStepDone);
                }
            }
            Some(kind @ ("call_started" | "call_completed")) => {
                self.web_call(&event["call"], kind == "call_completed");
            }
            _ => {}
        }
        if let Some(steps) = d["server_tool_calls"].as_array() {
            for step in steps {
                for call in step["calls"].as_array().into_iter().flatten() {
                    self.web_call(call, true);
                }
            }
            self.server_calls = Some(d["server_tool_calls"].clone());
        }
        if let Some(items) = d["annotations"].as_array() {
            if let Some(sink) = &self.sink {
                for item in items {
                    sink(ModelDelta::UrlCitation(item));
                }
            }
            self.annotations = Some(d["annotations"].clone());
        }
        if let Some(calls) = d["tool_calls"].as_array() {
            for part in calls {
                let index = part["index"].as_u64().ok_or_else(protocol)?;
                if index >= 32 {
                    return Err(protocol());
                }
                let call = self.calls.entry(index).or_default();
                if let Some(id) = part["id"].as_str() {
                    call.id.push_str(id)
                }
                let f = &part["function"];
                if let Some(n) = f["name"].as_str() {
                    call.name.push_str(n)
                }
                if let Some(a) = f["arguments"].as_str() {
                    call.args.push_str(a)
                }
            }
        }
        if self.decoded_bytes() > MAX_STREAM_CONTENT {
            return Err(stream_limit());
        }
        if let Some(reason) = c["finish_reason"].as_str().filter(|s| !s.is_empty()) {
            if !matches!(reason, "stop" | "tool_calls" | "function_call") {
                return Err(Error::new("incomplete_completion", reason));
            }
            self.finished = true
        }
        Ok(())
    }
    fn finish(mut self) -> Result<Value> {
        if !self.stream {
            let v: Value = serde_json::from_slice(&self.bytes).map_err(|_| protocol())?;
            if self.sink.is_none() {
                return Ok(v);
            }
            let choice = &v["choices"][0];
            if !matches!(
                choice["finish_reason"].as_str(),
                Some("stop" | "tool_calls" | "function_call")
            ) {
                return Err(protocol());
            }
            let message = &choice["message"];
            if message["role"] != "assistant" {
                return Err(protocol());
            }
            if let Some(sink) = &self.sink {
                for step in message["server_tool_calls"]
                    .as_array()
                    .into_iter()
                    .flatten()
                {
                    if let Some(s) = step["reasoning_content"].as_str().filter(|s| !s.is_empty()) {
                        sink(ModelDelta::Reasoning(s));
                    }
                    sink(ModelDelta::ReasoningStepDone);
                    for call in step["calls"].as_array().into_iter().flatten() {
                        sink(ModelDelta::WebCall {
                            call,
                            finished: true,
                        });
                    }
                }
                if let Some(part) = message["reasoning_content"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                {
                    sink(ModelDelta::Reasoning(part));
                }
                if let Some(s) = message["content"].as_str() {
                    sink(ModelDelta::Text(s));
                }
                for item in message["annotations"].as_array().into_iter().flatten() {
                    sink(ModelDelta::UrlCitation(item));
                }
            }
            return Ok(message.clone());
        }
        self.line()?;
        self.event()?;
        if !self.finished {
            return Err(protocol());
        }
        let mut m = json!({"role":"assistant","content":self.content});
        if let Some(extra) = self.reasoning_content {
            m["reasoning_content"] = Value::String(extra);
        }
        if let Some(calls) = self.server_calls {
            m["server_tool_calls"] = calls;
        }
        if let Some(items) = self.annotations {
            m["annotations"] = items;
        }
        if !self.calls.is_empty() {
            let mut calls = vec![];
            for (_, c) in self.calls {
                if c.id.is_empty() || c.name.is_empty() {
                    return Err(protocol());
                }
                calls.push(json!({"id":c.id,"type":"function","function":{"name":c.name,"arguments":c.args}}))
            }
            m["tool_calls"] = calls.into();
        }
        Ok(m)
    }
}
#[cfg(target_vendor = "apple")]
#[path = "model_apple.rs"]
mod apple;
#[cfg(target_vendor = "apple")]
use apple::transport;
#[cfg(target_os = "linux")]
#[path = "model_curl.rs"]
mod linux;
#[cfg(target_os = "linux")]
use linux::transport;
#[cfg(target_os = "windows")]
async fn transport(
    request: HttpRequest,
    cancel: Cancel,
    sink: Option<ModelDeltaSink>,
) -> Result<Value> {
    use futures_util::io::AsyncReadExt;
    use nyquest_interface::{
        Body, Method, Request,
        r#async::{AsyncBackend, AsyncClient, AsyncResponse},
        client::{CachingBehavior, ClientOptions},
    };
    let backend = nyquest_backend_winrt::WinrtBackend;
    let network = |_| Error::new("network", "Could not communicate with the provider");
    let options = ClientOptions {
        follow_redirects: false,
        use_cookies: false,
        caching_behavior: CachingBehavior::Disabled,
        max_response_buffer_size: Some(if sink.is_some() {
            MAX_STREAM_WIRE
        } else {
            MAX_REPLY
        } as u64),
        ..Default::default()
    };
    let client = AsyncBackend::create_async_client(&backend, options)
        .await
        .map_err(network)?;
    let req = Request {
        method: if request.body.is_some() {
            Method::Post
        } else {
            Method::Get
        },
        relative_uri: request.url.into(),
        additional_headers: request
            .headers
            .into_iter()
            .filter(|(k, _)| *k != "Content-Type")
            .map(|(k, v)| (k.into(), v.into()))
            .collect(),
        body: request.body.map(|b| Body::Bytes {
            content: b.into_bytes().into(),
            content_type: "application/json".into(),
        }),
    };
    cancel.check()?;
    let mut res = Box::pin(AsyncClient::request(&client, req).await.map_err(network)?);
    status_for(res.status(), request.kind)?;
    let mut decoder = Decoder::new(
        res.get_header("content-type")
            .map_err(network)?
            .first()
            .map(String::as_str)
            .unwrap_or(""),
        sink,
    );
    let mut buf = [0; 8192];
    loop {
        cancel.check()?;
        let n = res
            .read(&mut buf)
            .await
            .map_err(|_| Error::new("network", "Provider connection interrupted"))?;
        if n == 0 {
            break;
        }
        decoder.feed(&buf[..n])?;
        if decoder.done {
            break;
        }
    }
    decoder.finish()
}
#[cfg(target_os = "android")]
#[path = "model_android.rs"]
mod android;
#[cfg(target_os = "android")]
use android::transport;
#[cfg(target_arch = "wasm32")]
async fn transport(
    request: HttpRequest,
    cancel: Cancel,
    sink: Option<ModelDeltaSink>,
) -> Result<Value> {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{
        AbortController, ReadableStreamDefaultReader, RequestInit, RequestRedirect, Response,
    };
    let network = |_: JsValue| Error::new("network", "Browser could not reach the provider");
    struct Abort(AbortController);
    impl Drop for Abort {
        fn drop(&mut self) {
            self.0.abort()
        }
    }
    let abort = Abort(AbortController::new().map_err(network)?);
    let init = RequestInit::new();
    init.set_method(request.method());
    if request.body.is_none() {
        init.set_credentials(web_sys::RequestCredentials::Omit);
    }
    init.set_redirect(RequestRedirect::Error);
    init.set_signal(Some(&abort.0.signal()));
    if let Some(body) = request.body {
        init.set_body(&body.into());
    }
    let headers = web_sys::Headers::new().map_err(network)?;
    for (name, value) in request.headers {
        headers.set(name, &value).map_err(network)?;
    }
    init.set_headers(&headers);
    let window =
        web_sys::window().ok_or_else(|| Error::new("network", "Browser window unavailable"))?;
    let resp: Response = JsFuture::from(window.fetch_with_str_and_init(&request.url, &init))
        .await
        .map_err(network)?
        .dyn_into()
        .map_err(network)?;
    status_for(resp.status(), request.kind)?;
    let mut decoder = Decoder::new(
        &resp
            .headers()
            .get("Content-Type")
            .map_err(network)?
            .unwrap_or_default(),
        sink,
    );
    let reader: ReadableStreamDefaultReader = resp
        .body()
        .ok_or_else(protocol)?
        .get_reader()
        .unchecked_into();
    loop {
        cancel.check()?;
        let part = JsFuture::from(reader.read()).await.map_err(network)?;
        if js_sys::Reflect::get(&part, &"done".into())
            .map_err(network)?
            .as_bool()
            == Some(true)
        {
            break;
        }
        let bytes = js_sys::Uint8Array::new(
            &js_sys::Reflect::get(&part, &"value".into()).map_err(network)?,
        );
        if bytes.length() as usize > MAX_REPLY {
            return Err(protocol());
        }
        decoder.feed(&bytes.to_vec())?;
        if decoder.done {
            break;
        }
    }
    decoder.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn page_errors_identify_the_resource_that_failed() {
        assert_eq!(status(403, true).unwrap_err().code, "page_access_denied");
        assert_eq!(status(404, true).unwrap_err().code, "page_unavailable");
        assert_eq!(status(401, true).unwrap_err().code, "authentication");
        assert_eq!(status(404, false).unwrap_err().code, "model_or_endpoint");
    }
    #[test]
    fn hosted_web_events_preserve_history_and_unicode_citations() {
        let events = Arc::new(std::sync::Mutex::new(Vec::new()));
        let captured = events.clone();
        let mut decoder = Decoder::new(
            "text/event-stream",
            Some(Arc::new(move |event| {
                captured.lock().unwrap().push(match event {
                    ModelDelta::WebCall {
                        finished: false, ..
                    } => "started",
                    ModelDelta::WebCall {
                        call,
                        finished: true,
                    } => {
                        assert_eq!(call["action"]["type"], "search");
                        assert_eq!(call["status"], "completed");
                        "completed"
                    }
                    ModelDelta::UrlCitation(_) => "citation",
                    ModelDelta::ReasoningStepDone => "step",
                    ModelDelta::Reasoning(_) => "reasoning",
                    ModelDelta::Text(_) => "text",
                });
            })),
        );
        let call = json!({"id":"c","type":"deepseek_web_search","action":{"type":"search","queries":["sample"]},"status":"completed"});
        let steps = json!([{"index":0,"calls":[call],"reasoning_content":"first"}]);
        let annotations = json!([{"type":"url_citation","url_citation":{"title":"Source","url":"https://example.org","start_index":0,"end_index":1}}]);
        for choice in [
            json!({"delta":{"reasoning_content":"first"}}),
            json!({"delta":{},"server_tool_event":{"type":"step_reasoning_done","step":0}}),
            json!({"delta":{},"server_tool_event":{"type":"call_started","call":call}}),
            json!({"delta":{},"server_tool_event":{"type":"call_completed","call":{"id":"c","status":"completed"}}}),
            json!({"delta":{"reasoning_content":"last","content":"答"}}),
            json!({"delta":{"server_tool_calls":steps,"annotations":annotations},"finish_reason":"stop"}),
        ] {
            decoder
                .feed(format!("data: {}\n\n", json!({"choices":[choice]})).as_bytes())
                .unwrap();
        }
        let answer = decoder.finish().unwrap();
        assert_eq!(answer["reasoning_content"], "last");
        assert_eq!(answer["server_tool_calls"], steps);
        assert_eq!(answer["annotations"], annotations);
        assert_eq!(
            *events.lock().unwrap(),
            [
                "reasoning",
                "step",
                "started",
                "completed",
                "reasoning",
                "text",
                "citation"
            ]
        );
    }

    #[test]
    fn json_chat_emits_provider_reasoning_before_reply_and_skips_absent_fields() {
        for part in [Some("sample field"), Some(""), None] {
            let events = Arc::new(std::sync::Mutex::new(Vec::new()));
            let collected = events.clone();
            let mut decoder = Decoder::new(
                "application/json",
                Some(Arc::new(move |delta| {
                    let (kind, s) = match delta {
                        ModelDelta::Text(s) => ("reply", s),
                        ModelDelta::Reasoning(s) => ("reasoning", s),
                        _ => panic!("unexpected provider metadata"),
                    };
                    collected.lock().unwrap().push((kind, s.to_owned()));
                })),
            );
            let mut message = json!({"role":"assistant","content":"answer"});
            if let Some(part) = part {
                message["reasoning_content"] = json!(part);
            }
            decoder
                .feed(
                    json!({"choices":[{"message":message,"finish_reason":"stop"}]})
                        .to_string()
                        .as_bytes(),
                )
                .unwrap();
            assert_eq!(decoder.finish().unwrap(), message);
            let mut expected = Vec::new();
            if let Some(part) = part.filter(|s| !s.is_empty()) {
                expected.push(("reasoning", part.to_owned()));
            }
            expected.push(("reply", "answer".to_owned()));
            assert_eq!(*events.lock().unwrap(), expected);
        }
    }
    #[test]
    fn streaming_frames_can_split_utf8_and_interleave_tool_calls() {
        let text = Arc::new(std::sync::Mutex::new(Vec::new()));
        let target = text.clone();
        let mut d = Decoder::new(
            "text/event-stream",
            Some(Arc::new(move |delta| {
                let part = match delta {
                    ModelDelta::Text(s) => ("text", s.to_owned()),
                    ModelDelta::Reasoning(s) => ("reasoning", s.to_owned()),
                    _ => panic!("unexpected provider metadata"),
                };
                target.lock().unwrap().push(part);
            })),
        );
        let a = json!({"choices":[{"delta":{"reasoning_content":"test-opaque","content":"好","tool_calls":[{"index":1,"id":"b","function":{"name":"second","arguments":"{"}},{"index":0,"id":"a","function":{"name":"exec_","arguments":"{}"}}]}}]});
        let b = json!({"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"name":"cli"}},{"index":1,"function":{"arguments":"}"}}]},"finish_reason":"tool_calls"}]});
        let stream = format!(": comment\r\ndata: {a}\r\n\r\ndata: {b}\n\ndata: [DONE]\n\n");
        for byte in stream.as_bytes() {
            d.feed(&[*byte]).unwrap()
        }
        let m = d.finish().unwrap();
        assert_eq!(m["reasoning_content"], "test-opaque");
        assert_eq!(m["tool_calls"][0]["function"]["name"], "exec_cli");
        assert_eq!(m["tool_calls"][1]["function"]["arguments"], "{}");
        assert_eq!(
            *text.lock().unwrap(),
            [("reasoning", "test-opaque".into()), ("text", "好".into())]
        );
        let mut d = Decoder::new("text/event-stream", Some(Arc::new(|_| {})));
        d.feed(format!("data: {a}\n\n").as_bytes()).unwrap();
        assert!(d.finish().is_err());
    }

    #[test]
    fn sse_stream_exceeding_one_mib_wire_bytes_decodes_cleanly() {
        let mut d = Decoder::new("text/event-stream; charset=utf-8", Some(Arc::new(|_| {})));
        // ~200 bytes per frame × 6000 frames > 1 MiB raw SSE wire bytes, while
        // the decoded payload is only 6 KiB.
        let frame = format!(
            "data: {}\n\n",
            json!({
                "id": "chatcmpl-0123456789abcdef0123456789abcdef",
                "object": "chat.completion.chunk",
                "model": "reasoning-model",
                "error": null,
                "choices": [{"index": 0, "delta": {"reasoning_content": "a"}, "finish_reason": ""}]
            })
        );
        assert!(frame.len() * 6000 > MAX_REPLY);
        for _ in 0..6000 {
            d.feed(frame.as_bytes()).unwrap();
        }
        d.feed(b"data: {\"choices\":[{\"delta\":{\"content\":\"ok\"},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n")
            .unwrap();
        let m = d.finish().unwrap();
        assert_eq!(m["content"], "ok");
        assert_eq!(m["reasoning_content"].as_str().unwrap().len(), 6000);
    }

    #[test]
    fn non_streaming_response_still_enforces_one_mib_limit() {
        let mut d = Decoder::new("application/json", None);
        let chunk = vec![b' '; 64 * 1024];
        for _ in 0..16 {
            d.feed(&chunk).unwrap();
        }
        let err = d.feed(b" ").unwrap_err();
        assert_eq!(err.code, "response_limit");
    }
}
