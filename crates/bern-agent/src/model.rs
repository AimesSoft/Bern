use super::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub trait ModelClient: Send + Sync {
    fn complete(
        &self,
        account: Account,
        request: Value,
        cancel: Cancel,
        text: TextSink,
    ) -> Task<'_, Result<Value>>;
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
        Box::pin(transport(
            HttpRequest::chat(account, request),
            cancel,
            Some(text),
        ))
    }
}
/// Platform transports share request construction; lookup requests never receive model credentials.
pub(crate) struct HttpRequest {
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
pub(crate) async fn web_json(url: String, cancel: Cancel) -> Result<Value> {
    transport(
        HttpRequest {
            url,
            headers: vec![("Accept", "application/json".into())],
            body: None,
        },
        cancel,
        None,
    )
    .await
}
const MAX_REPLY: usize = 1024 * 1024;
fn protocol() -> Error {
    Error::new("invalid_response", "Invalid or incomplete chat completion")
}
fn status(n: u16) -> Result<()> {
    if (200..300).contains(&n) {
        return Ok(());
    }
    let code = match n {
        401 | 403 => "authentication",
        404 => "model_or_endpoint",
        429 => "rate_limited",
        _ => "provider_error",
    };
    Err(Error::new(code, format!("Provider returned HTTP {n}")))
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
    calls: BTreeMap<u64, Call>,
    finished: bool,
    done: bool,
    text: Option<TextSink>,
}
impl Decoder {
    fn new(content_type: &str, text: Option<TextSink>) -> Self {
        Self {
            stream: text.is_some() && content_type.starts_with("text/event-stream"),
            bytes: Vec::new(),
            event: String::new(),
            size: 0,
            content: String::new(),
            calls: BTreeMap::new(),
            finished: false,
            done: false,
            text,
        }
    }
    fn feed(&mut self, chunk: &[u8]) -> Result<()> {
        self.size = self.size.saturating_add(chunk.len());
        if self.size > MAX_REPLY {
            return Err(Error::new(
                "response_limit",
                "Provider response exceeds 1 MiB",
            ));
        }
        if !self.stream {
            self.bytes.extend_from_slice(chunk);
            return Ok(());
        }
        for &b in chunk {
            if b == b'\n' {
                self.line()?
            } else {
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
            self.event.push_str(data.strip_prefix(' ').unwrap_or(data));
            self.event.push('\n')
        }
        Ok(())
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
        if v.get("error").is_some() {
            return Err(Error::new(
                "provider_error",
                "Provider interrupted the stream",
            ));
        }
        let Some(c) = v["choices"].get(0) else {
            return Ok(());
        };
        let d = &c["delta"];
        if let Some(s) = d["content"].as_str() {
            self.content.push_str(s);
            if let Some(text) = &self.text {
                text(s)
            }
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
        if let Some(reason) = c["finish_reason"].as_str() {
            if !matches!(reason, "stop" | "tool_calls") {
                return Err(Error::new("incomplete_completion", reason));
            }
            self.finished = true
        }
        Ok(())
    }
    fn finish(mut self) -> Result<Value> {
        if !self.stream {
            let v: Value = serde_json::from_slice(&self.bytes).map_err(|_| protocol())?;
            if self.text.is_none() {
                return Ok(v);
            }
            let choice = &v["choices"][0];
            if !matches!(
                choice["finish_reason"].as_str(),
                Some("stop" | "tool_calls")
            ) {
                return Err(protocol());
            }
            let message = &choice["message"];
            if message["role"] != "assistant" {
                return Err(protocol());
            }
            if let (Some(s), Some(text)) = (message["content"].as_str(), &self.text) {
                text(s);
            }
            return Ok(message.clone());
        }
        self.line()?;
        self.event()?;
        if !self.finished {
            return Err(protocol());
        }
        let mut m = json!({"role":"assistant","content":self.content});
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
#[cfg(any(target_os = "linux", target_os = "windows"))]
async fn transport(request: HttpRequest, cancel: Cancel, text: Option<TextSink>) -> Result<Value> {
    use futures_util::io::AsyncReadExt;
    use nyquest_interface::{
        Body, Method, Request,
        r#async::{AsyncBackend, AsyncClient, AsyncResponse},
        client::{CachingBehavior, ClientOptions},
    };
    #[cfg(target_os = "windows")]
    let backend = nyquest_backend_winrt::WinrtBackend;
    #[cfg(target_os = "linux")]
    let backend = {
        nyquest_backend_curl::init();
        nyquest_backend_curl::CurlBackend::default()
    };
    let network = |_| Error::new("network", "Could not communicate with the provider");
    let options = ClientOptions {
        follow_redirects: false,
        use_cookies: false,
        caching_behavior: CachingBehavior::Disabled,
        max_response_buffer_size: Some(MAX_REPLY as u64),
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
    status(res.status())?;
    let mut decoder = Decoder::new(
        res.get_header("content-type")
            .map_err(network)?
            .first()
            .map(String::as_str)
            .unwrap_or(""),
        text,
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
async fn transport(request: HttpRequest, cancel: Cancel, text: Option<TextSink>) -> Result<Value> {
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
    status(resp.status())?;
    let mut decoder = Decoder::new(
        &resp
            .headers()
            .get("Content-Type")
            .map_err(network)?
            .unwrap_or_default(),
        text,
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
    fn streaming_frames_can_split_utf8_and_interleave_tool_calls() {
        let text = Arc::new(std::sync::Mutex::new(String::new()));
        let target = text.clone();
        let mut d = Decoder::new(
            "text/event-stream",
            Some(Arc::new(move |s| target.lock().unwrap().push_str(s))),
        );
        let a = json!({"choices":[{"delta":{"content":"好","tool_calls":[{"index":1,"id":"b","function":{"name":"second","arguments":"{"}},{"index":0,"id":"a","function":{"name":"exec_","arguments":"{}"}}]}}]});
        let b = json!({"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"name":"cli"}},{"index":1,"function":{"arguments":"}"}}]},"finish_reason":"tool_calls"}]});
        let stream = format!(": comment\r\ndata: {a}\r\n\r\ndata: {b}\n\ndata: [DONE]\n\n");
        for byte in stream.as_bytes() {
            d.feed(&[*byte]).unwrap()
        }
        let m = d.finish().unwrap();
        assert_eq!(m["tool_calls"][0]["function"]["name"], "exec_cli");
        assert_eq!(m["tool_calls"][1]["function"]["arguments"], "{}");
        assert_eq!(*text.lock().unwrap(), "好");
        let mut d = Decoder::new("text/event-stream", Some(Arc::new(|_| {})));
        d.feed(format!("data: {a}\n\n").as_bytes()).unwrap();
        assert!(d.finish().is_err());
    }
}
