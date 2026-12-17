//! Keep the session until the stream finishes so dropping the request cancels
//! the native task even while connecting or waiting for the first header.
use super::*;
use block2::DynBlock;
use futures_channel::mpsc;
use futures_util::StreamExt;
use objc2::{
    AllocAnyThread, DefinedClass, define_class, msg_send, rc::Retained, runtime::ProtocolObject,
};
use objc2_foundation::{
    NSData, NSError, NSHTTPURLResponse, NSMutableURLRequest, NSObject, NSObjectProtocol, NSString,
    NSURL, NSURLRequest, NSURLResponse, NSURLSession, NSURLSessionConfiguration,
    NSURLSessionDataDelegate, NSURLSessionDataTask, NSURLSessionDelegate,
    NSURLSessionResponseDisposition, NSURLSessionTask, NSURLSessionTaskDelegate,
};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

enum Frame {
    Headers(String),
    Data(Vec<u8>),
    End,
}
struct Stream {
    kind: HttpKind,
    expect_stream: bool,
    is_stream: AtomicBool,
    events: mpsc::UnboundedSender<Result<Frame>>,
    received: AtomicUsize,
}
define_class!(
    // NSObject has no subclassing requirements. NSURLSession invokes the delegate
    // on its own serial queue. The ivars shared with Rust are thread-safe.
    #[unsafe(super = NSObject)]
    #[name = "BernAgentURLDelegate"]
    #[ivars = Stream]
    struct Delegate;
    unsafe impl NSObjectProtocol for Delegate {}
    unsafe impl NSURLSessionDelegate for Delegate {}
    unsafe impl NSURLSessionTaskDelegate for Delegate {
        #[unsafe(method(URLSession:task:willPerformHTTPRedirection:newRequest:completionHandler:))]
        fn redirect(
            &self,
            _: &NSURLSession,
            _: &NSURLSessionTask,
            _: &NSHTTPURLResponse,
            _: &NSURLRequest,
            complete: &DynBlock<dyn Fn(*mut NSURLRequest)>,
        ) {
            complete.call((std::ptr::null_mut(),));
        }
        #[unsafe(method(URLSession:task:didCompleteWithError:))]
        fn complete(&self, _: &NSURLSession, _: &NSURLSessionTask, error: Option<&NSError>) {
            let frame = match error {
                Some(_) => Err(network()),
                None => Ok(Frame::End),
            };
            let _ = self.ivars().events.unbounded_send(frame);
        }
    }
    unsafe impl NSURLSessionDataDelegate for Delegate {
        #[unsafe(method(URLSession:dataTask:didReceiveResponse:completionHandler:))]
        fn headers(
            &self,
            _: &NSURLSession,
            _: &NSURLSessionDataTask,
            response: &NSURLResponse,
            complete: &DynBlock<dyn Fn(NSURLSessionResponseDisposition)>,
        ) {
            let headers = response
                .downcast_ref::<NSHTTPURLResponse>()
                .ok_or_else(network)
                .and_then(|response| {
                    status_for(response.statusCode() as u16, self.ivars().kind)?;
                    let mime = response
                        .MIMEType()
                        .map(|value| value.to_string())
                        .unwrap_or_default();
                    if self.ivars().expect_stream && is_event_stream(&mime) {
                        self.ivars().is_stream.store(true, Ordering::Release);
                    }
                    Ok(Frame::Headers(mime))
                });
            let accept = headers.is_ok() && !self.ivars().events.is_closed();
            let _ = self.ivars().events.unbounded_send(headers);
            complete.call((if accept {
                NSURLSessionResponseDisposition::Allow
            } else {
                NSURLSessionResponseDisposition::Cancel
            },));
        }
        #[unsafe(method(URLSession:dataTask:didReceiveData:))]
        fn chunk(&self, _: &NSURLSession, task: &NSURLSessionDataTask, data: &NSData) {
            let state = self.ivars();
            let len = data.length();
            let streaming = state.is_stream.load(Ordering::Acquire);
            let limit = if streaming {
                MAX_STREAM_WIRE
            } else {
                MAX_REPLY
            };
            let previous = state.received.fetch_add(len, Ordering::Relaxed);
            if previous.saturating_add(len) > limit {
                let err = if streaming {
                    stream_limit()
                } else {
                    response_limit()
                };
                let _ = state.events.unbounded_send(Err(err));
                task.cancel();
            } else if state
                .events
                .unbounded_send(Ok(Frame::Data(data.to_vec())))
                .is_err()
            {
                task.cancel();
            }
        }
    }
);
fn network() -> Error {
    Error::new("network", "Could not communicate with the provider")
}
struct Session(Retained<NSURLSession>);
impl Drop for Session {
    fn drop(&mut self) {
        self.0.invalidateAndCancel();
    }
}
pub(super) async fn transport(
    request: HttpRequest,
    cancel: Cancel,
    sink: Option<ModelDeltaSink>,
) -> Result<Value> {
    cancel.check()?;
    let url = NSURL::URLWithString(&NSString::from_str(&request.url)).ok_or_else(network)?;
    let req = NSMutableURLRequest::requestWithURL(&url);
    req.setHTTPMethod(&NSString::from_str(request.method()));
    for (name, value) in request.headers {
        req.setValue_forHTTPHeaderField(
            Some(&NSString::from_str(&value)),
            &NSString::from_str(name),
        );
    }
    if let Some(body) = request.body {
        req.setHTTPBody(Some(&NSData::with_bytes(body.as_bytes())));
    }
    let (events, mut incoming) = mpsc::unbounded();
    let ivars = Stream {
        kind: request.kind,
        expect_stream: sink.is_some(),
        is_stream: AtomicBool::new(false),
        events,
        received: AtomicUsize::new(0),
    };
    let object = Delegate::alloc().set_ivars(ivars);
    // Initialize NSObject after installing the Rust ivars.
    let delegate: Retained<Delegate> = unsafe { msg_send![super(object), init] };
    let config = NSURLSessionConfiguration::ephemeralSessionConfiguration();
    config.setHTTPShouldSetCookies(false);
    // Keep the native socket idle timeout above the agent's step timeout so
    // bounded / bounded_idle remains the single authoritative deadline.
    config.setTimeoutIntervalForRequest(300.0);
    // NSURLSession retains the delegate and provides its own serial callback queue.
    let session = Session(unsafe {
        NSURLSession::sessionWithConfiguration_delegate_delegateQueue(
            &config,
            Some(ProtocolObject::from_ref(&*delegate)),
            None,
        )
    });
    session.0.dataTaskWithRequest(&req).resume();
    let Some(Frame::Headers(mime)) = incoming.next().await.transpose()? else {
        return Err(protocol());
    };
    let mut decoder = Decoder::new(&mime, sink);
    while let Some(frame) = incoming.next().await {
        cancel.check()?;
        match frame? {
            Frame::Data(bytes) => {
                decoder.feed(&bytes)?;
                if decoder.done {
                    break;
                }
            }
            Frame::End => break,
            Frame::Headers(_) => return Err(protocol()),
        }
    }
    decoder.finish()
}
