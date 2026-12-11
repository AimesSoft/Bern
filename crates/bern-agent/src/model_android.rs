use super::*;
use jni::{
    JNIEnv, JavaVM,
    objects::{GlobalRef, JObject, JString, JValue},
};
use std::sync::Mutex;

fn network(_: jni::errors::Error) -> Error {
    Error::new("network", "Android could not communicate with the provider")
}
fn vm() -> Result<JavaVM> {
    // The Compose host installs this process-wide VM before starting the engine.
    unsafe { JavaVM::from_raw(ndk_context::android_context().vm().cast()) }.map_err(network)
}
struct Disconnect(Arc<Mutex<Option<GlobalRef>>>, Cancel);
impl Drop for Disconnect {
    fn drop(&mut self) {
        self.1.cancel();
        if let Some(connection) = self.0.lock().unwrap().take() {
            std::thread::spawn(move || {
                if let Ok(vm) = vm()
                    && let Ok(mut env) = vm.attach_current_thread()
                {
                    let _ = env.call_method(connection.as_obj(), "disconnect", "()V", &[]);
                }
            });
        }
    }
}
pub(super) async fn transport(
    account: Account,
    request: Value,
    cancel: Cancel,
    text: TextSink,
) -> Result<Value> {
    let connection = Arc::new(Mutex::new(None));
    let stop = Cancel::new();
    let _guard = Disconnect(connection.clone(), stop.clone());
    let (tx, rx) = futures_channel::oneshot::channel();
    std::thread::spawn(move || {
        let result = (|| {
            let vm = vm()?;
            let mut env = vm.attach_current_thread().map_err(network)?;
            let url = env
                .new_string(format!("{}/chat/completions", account.base_url))
                .map_err(network)?;
            let obj = env
                .new_object("java/net/URL", "(Ljava/lang/String;)V", &[(&url).into()])
                .map_err(network)?;
            let conn = env
                .call_method(obj, "openConnection", "()Ljava/net/URLConnection;", &[])
                .and_then(|v| v.l())
                .map_err(network)?;
            {
                let mut slot = connection.lock().unwrap();
                stop.check()?;
                *slot = Some(env.new_global_ref(&conn).map_err(network)?);
            }
            let result = exchange(&mut env, &conn, account, request, cancel, stop, text);
            let _ = env.exception_clear();
            let _ = env.call_method(&conn, "disconnect", "()V", &[]);
            connection.lock().unwrap().take();
            result
        })();
        let _ = tx.send(result);
    });
    rx.await
        .map_err(|_| Error::new("network", "Android transport stopped"))?
}
fn exchange(
    env: &mut JNIEnv,
    conn: &JObject,
    account: Account,
    request: Value,
    cancel: Cancel,
    stop: Cancel,
    text: TextSink,
) -> Result<Value> {
    for (name, flag) in [
        ("setInstanceFollowRedirects", false),
        ("setUseCaches", false),
        ("setDoOutput", true),
    ] {
        env.call_method(conn, name, "(Z)V", &[JValue::Bool(flag.into())])
            .map_err(network)?;
    }
    for method in ["setConnectTimeout", "setReadTimeout"] {
        env.call_method(conn, method, "(I)V", &[120000.into()])
            .map_err(network)?;
    }
    let post = env.new_string("POST").map_err(network)?;
    env.call_method(
        conn,
        "setRequestMethod",
        "(Ljava/lang/String;)V",
        &[(&post).into()],
    )
    .map_err(network)?;
    let mut headers = vec![
        ("Content-Type", "application/json".to_owned()),
        ("Accept", "text/event-stream, application/json".into()),
    ];
    if let Some(k) = account.api_key {
        headers.push(("Authorization", format!("Bearer {k}")))
    }
    for (k, v) in headers {
        let k = env.new_string(k).map_err(network)?;
        let v = env.new_string(v).map_err(network)?;
        env.call_method(
            conn,
            "setRequestProperty",
            "(Ljava/lang/String;Ljava/lang/String;)V",
            &[(&k).into(), (&v).into()],
        )
        .map_err(network)?;
    }
    cancel.check()?;
    stop.check()?;
    let out = env
        .call_method(conn, "getOutputStream", "()Ljava/io/OutputStream;", &[])
        .and_then(|v| v.l())
        .map_err(network)?;
    let body = env
        .byte_array_from_slice(request.to_string().as_bytes())
        .map_err(network)?;
    env.call_method(&out, "write", "([B)V", &[(&body).into()])
        .map_err(network)?;
    env.call_method(&out, "close", "()V", &[])
        .map_err(network)?;
    let code = env
        .call_method(conn, "getResponseCode", "()I", &[])
        .and_then(|v| v.i())
        .map_err(network)?;
    status(code as u16)?;
    let ct = env
        .call_method(conn, "getContentType", "()Ljava/lang/String;", &[])
        .and_then(|v| v.l())
        .map_err(network)?;
    let ct = if ct.is_null() {
        String::new()
    } else {
        env.get_string(&JString::from(ct)).map_err(network)?.into()
    };
    let input = env
        .call_method(conn, "getInputStream", "()Ljava/io/InputStream;", &[])
        .and_then(|v| v.l())
        .map_err(network)?;
    let buffer = env.new_byte_array(8192).map_err(network)?;
    let mut data = [0i8; 8192];
    let mut decoder = Decoder::new(&ct, text);
    loop {
        stop.check()?;
        cancel.check()?;
        let n = env
            .call_method(&input, "read", "([B)I", &[(&buffer).into()])
            .and_then(|v| v.i())
            .map_err(network)?;
        if n < 0 {
            break;
        }
        let chunk = &mut data[..n as usize];
        env.get_byte_array_region(&buffer, 0, chunk)
            .map_err(network)?;
        // JNI jbyte and Rust u8 have identical byte representations.
        let bytes = unsafe { std::slice::from_raw_parts(chunk.as_ptr().cast::<u8>(), chunk.len()) };
        decoder.feed(bytes)?;
        if decoder.done {
            break;
        }
    }
    decoder.finish()
}
