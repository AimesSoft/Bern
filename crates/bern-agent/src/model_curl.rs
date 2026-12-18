//! Drive libcurl and consume its completion on one worker. The write callback
//! never pauses a transfer, so a final read cannot resume a completed handle.
use super::*;
use curl::{
    easy::{Easy2, Handler, List, WriteError},
    multi::Multi,
};
use futures_channel::oneshot;
use std::time::Duration;

struct Incoming {
    bytes: Vec<u8>,
    limit: usize,
    overflow: bool,
}

impl Incoming {
    fn new(limit: usize) -> Self {
        Self {
            bytes: Vec::new(),
            limit,
            overflow: false,
        }
    }
}

impl Handler for Incoming {
    fn write(&mut self, data: &[u8]) -> std::result::Result<usize, WriteError> {
        // A single perform() can deliver several chunks before control returns.
        if data.len() > self.limit.saturating_sub(self.bytes.len()) {
            self.overflow = true;
            return Ok(0);
        }
        self.bytes.extend_from_slice(data);
        Ok(data.len())
    }
}

fn network(e: curl::Error) -> Error {
    // Return only a numeric code and the generic description, never the URL or headers.
    Error::new(
        "network",
        format!("libcurl {} ({})", e.code(), e.description()),
    )
}

pub(super) async fn transport(
    request: HttpRequest,
    cancel: Cancel,
    sink: Option<ModelDeltaSink>,
) -> Result<Value> {
    cancel.check()?;
    let (tx, rx) = oneshot::channel();
    std::thread::spawn(move || {
        let result = exchange(request, sink, || {
            cancel.check()?;
            if tx.is_canceled() {
                return Err(Error::new("cancelled", "Request dropped"));
            }
            Ok(())
        });
        let _ = tx.send(result);
    });
    rx.await
        .map_err(|_| Error::new("network", "HTTP worker stopped"))?
}

fn exchange(
    request: HttpRequest,
    mut sink: Option<ModelDeltaSink>,
    active: impl Fn() -> Result<()>,
) -> Result<Value> {
    if !matches!(request.url.split_once("://"), Some(("http" | "https", _))) {
        return Err(Error::new(
            "invalid_endpoint",
            "Expected an HTTP(S) endpoint",
        ));
    }
    let limit = if sink.is_some() {
        MAX_STREAM_WIRE
    } else {
        MAX_REPLY
    };
    let mut easy = Easy2::new(Incoming::new(limit));
    easy.url(&request.url).map_err(network)?;
    #[cfg(test)]
    easy.noproxy("127.0.0.1").map_err(network)?;
    easy.follow_location(false).map_err(network)?;
    easy.accept_encoding("").map_err(network)?;
    let mut headers = List::new();
    for (key, value) in request.headers {
        if value.contains(['\r', '\n']) {
            return Err(Error::new("network", "Invalid HTTP header"));
        }
        headers
            .append(&format!("{key}: {value}"))
            .map_err(network)?;
    }
    easy.http_headers(headers).map_err(network)?;
    if let Some(body) = request.body {
        easy.post_fields_copy(body.as_bytes()).map_err(network)?;
    }

    let multi = Multi::new();
    let failed = |e: curl::MultiError| Error::new("network", e.to_string());
    let mut handle = multi.add2(easy).map_err(failed)?;
    let mut decoder = None;
    loop {
        active()?;
        let running = multi.perform().map_err(failed)?;
        active()?;
        let code = handle.response_code().map_err(network)?;
        if code >= 200 {
            status_for(code as u16, request.kind)?;
        }
        if handle.get_ref().overflow {
            return Err(response_limit());
        }
        if !handle.get_ref().bytes.is_empty() {
            let content_type = handle.content_type().map_err(network)?.unwrap_or_default();
            let decoder = decoder.get_or_insert_with(|| Decoder::new(content_type, sink.take()));
            let incoming = handle.get_mut();
            decoder.feed(&incoming.bytes)?;
            incoming.bytes.clear();
        }
        if running == 0 {
            // Even syntactically valid JSON can be a truncated HTTP transfer.
            let mut result = None;
            multi.messages(|message| result = message.result_for2(&handle));
            result.ok_or_else(protocol)?.map_err(network)?;
            break;
        }
        if decoder.as_ref().is_some_and(|d| d.done) {
            break;
        }
        // Dropping the future on timeout also stops an idle transfer.
        multi
            .poll(&mut [], Duration::from_millis(100))
            .map_err(failed)?;
    }
    decoder.ok_or_else(protocol)?.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::{TcpListener, TcpStream},
        sync::mpsc,
    };

    const TIMEOUT: Duration = Duration::from_secs(5);

    fn run(work: impl Future<Output = Result<Value>>) -> Result<Value> {
        futures_executor::block_on(crate::run::bounded(work, &Cancel::new(), 5_000))
    }

    fn serve(
        reply: impl FnOnce(TcpStream) + Send + 'static,
    ) -> (String, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            listener.set_nonblocking(true).unwrap();
            let deadline = std::time::Instant::now() + TIMEOUT;
            let socket = loop {
                match listener.accept() {
                    Ok((socket, _)) => break socket,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        assert!(std::time::Instant::now() < deadline, "no loopback request");
                        std::thread::sleep(Duration::from_millis(1));
                    }
                    Err(e) => panic!("{e}"),
                }
            };
            socket.set_nonblocking(false).unwrap();
            socket.set_read_timeout(Some(TIMEOUT)).unwrap();
            socket.set_write_timeout(Some(TIMEOUT)).unwrap();
            let mut reader = BufReader::new(&socket);
            let mut length = 0;
            for line in reader.by_ref().lines() {
                let line = line.unwrap();
                if line.is_empty() {
                    break;
                }
                if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length: ") {
                    length = n.parse().unwrap();
                }
            }
            reader.read_exact(&mut vec![0; length]).unwrap();
            reply(socket);
        });
        (url, server)
    }

    fn get(response: Vec<u8>) -> Result<Value> {
        let (url, server) = serve(move |mut socket| {
            let _ = socket.write_all(&response);
        });
        let result = run(web_json(url, Cancel::new()));
        server.join().unwrap();
        result
    }

    #[test]
    fn http_completion_respects_framing_and_decompression() {
        for body in [
            "Content-Length: 2\r\n\r\n{}",
            "Connection: close\r\n\r\n{}",
            "Transfer-Encoding: chunked\r\n\r\n1\r\n{\r\n1\r\n}\r\n0\r\n\r\n",
        ] {
            let response = format!("HTTP/1.1 200 OK\r\n{body}");
            assert_eq!(get(response.into_bytes()).unwrap(), json!({}));
        }
        // gzip of "{}". The wire length differs from the number of decoded bytes.
        let mut gzip =
            b"HTTP/1.1 200 OK\r\nContent-Encoding: gzip\r\nContent-Length: 22\r\n\r\n".to_vec();
        gzip.extend_from_slice(&[
            31, 139, 8, 0, 0, 0, 0, 0, 0, 3, 171, 174, 5, 0, 67, 191, 166, 163, 2, 0, 0, 0,
        ]);
        assert_eq!(get(gzip).unwrap(), json!({}));
        for body in [
            "Content-Length: 3\r\n\r\n{}",
            "Transfer-Encoding: chunked\r\n\r\n2\r\n{}\r\n",
        ] {
            let response = format!("HTTP/1.1 200 OK\r\n{body}");
            assert_eq!(get(response.into_bytes()).unwrap_err().code, "network");
        }
        let mut large = b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n".to_vec();
        large.extend(std::iter::repeat_n(b' ', MAX_REPLY + 1));
        assert_eq!(get(large).unwrap_err().code, "response_limit");
    }

    #[test]
    fn chat_streams_before_eof_and_stops_on_done() {
        let (tx, rx) = mpsc::channel();
        let (url, server) = serve(move |mut socket| {
            socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\ndata: {\"choices\":[{\"delta\":{\"content\":\"ok\"}}]}\n\n").unwrap();
            assert_eq!(rx.recv_timeout(TIMEOUT).unwrap(), "ok");
            socket
                .write_all(
                    b"data: {\"choices\":[{\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n",
                )
                .unwrap();
            assert_eq!(socket.read(&mut [0]).unwrap(), 0);
        });
        let request = HttpRequest::chat(
            Account {
                provider: crate::settings::Provider::Api,
                base_url: url,
                model: String::new(),
                cli_command: String::new(),
                api_key: None,
            },
            json!({"stream":true}),
        );
        let sink: ModelDeltaSink = Arc::new(move |delta| {
            if let ModelDelta::Text(text) = delta {
                tx.send(text.to_owned()).unwrap();
            }
        });
        let reply = run(transport(request, Cancel::new(), Some(sink))).unwrap();
        assert_eq!(reply["content"], "ok");
        server.join().unwrap();
    }

    #[test]
    fn dropping_a_pending_request_closes_the_connection() {
        let (tx, rx) = oneshot::channel();
        let (url, server) = serve(move |mut socket| {
            tx.send(()).unwrap();
            assert_eq!(socket.read(&mut [0]).unwrap(), 0);
        });
        futures_executor::block_on(async {
            let work = Box::pin(web_json(url, Cancel::new()));
            match futures_util::future::select(rx, work).await {
                futures_util::future::Either::Left((Ok(()), pending)) => drop(pending),
                _ => panic!("request ended before cancellation"),
            }
        });
        server.join().unwrap();
    }
}
