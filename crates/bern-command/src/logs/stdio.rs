//! Optional capture of process `stderr` and `stdout` into `bern::logs`.
//!
//! Capturing works by redirecting the process file descriptors through a pipe
//! and teeing every chunk both back to the original descriptor (so terminals
//! and debuggers continue to see output) and line-by-line into `bern::logs`
//! under [`super::Source::Stdio`].

#[cfg(any(unix, windows))]
use super::{Level, Source, record};
use bern_protocol::CommandError;

/// Which standard streams to capture into `bern::logs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StdioCapture {
    pub stderr: bool,
    pub stdout: bool,
}

impl StdioCapture {
    /// Capture `stderr` only (recommended default for C/C++ library diagnostics).
    pub const fn stderr_only() -> Self {
        Self {
            stderr: true,
            stdout: false,
        }
    }

    /// Capture both `stderr` and `stdout`.
    pub const fn both() -> Self {
        Self {
            stderr: true,
            stdout: true,
        }
    }
}

impl Default for StdioCapture {
    fn default() -> Self {
        Self::stderr_only()
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn emit_lines(pending: &mut Vec<u8>, chunk: &[u8], level: Level, target: &'static str) {
    pending.extend_from_slice(chunk);
    while let Some(pos) = pending.iter().position(|&b| b == b'\n') {
        let mut line = pending.drain(..=pos).collect::<Vec<u8>>();
        if line.last() == Some(&b'\n') {
            line.pop();
        }
        if line.last() == Some(&b'\r') {
            line.pop();
        }
        let text = String::from_utf8_lossy(&line);
        if !text.is_empty() {
            record(level, Source::Stdio, target, text.into_owned());
        }
    }
    // Bound partial lines without newlines so unbounded binary/progress output
    // cannot grow memory without limit.
    const MAX_LINE_BYTES: usize = 8 * 1024;
    if pending.len() >= MAX_LINE_BYTES {
        let text = String::from_utf8_lossy(pending).into_owned();
        pending.clear();
        if !text.is_empty() {
            record(level, Source::Stdio, target, text);
        }
    }
}

#[cfg(unix)]
mod imp {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread;

    static STDERR_INSTALLED: AtomicBool = AtomicBool::new(false);
    static STDOUT_INSTALLED: AtomicBool = AtomicBool::new(false);

    fn install_fd(
        fd: libc::c_int,
        guard: &AtomicBool,
        level: Level,
        target: &'static str,
    ) -> Result<(), CommandError> {
        if guard.swap(true, Ordering::AcqRel) {
            return Ok(());
        }
        // SAFETY: POSIX `dup`, `pipe`, `dup2`, and `close` operate on valid file
        // descriptors and check every return code.
        let (read_fd, orig_fd) = unsafe {
            let orig = libc::dup(fd);
            let mut fds = [-1 as libc::c_int; 2];
            if libc::pipe(fds.as_mut_ptr()) != 0 {
                if orig >= 0 {
                    libc::close(orig);
                }
                guard.store(false, Ordering::Release);
                return Err(CommandError::new(
                    "stdio_capture_failed",
                    format!("cannot create pipe for {target}"),
                ));
            }
            if libc::dup2(fds[1], fd) < 0 {
                libc::close(fds[0]);
                libc::close(fds[1]);
                if orig >= 0 {
                    libc::close(orig);
                }
                guard.store(false, Ordering::Release);
                return Err(CommandError::new(
                    "stdio_capture_failed",
                    format!("cannot redirect {target}"),
                ));
            }
            libc::close(fds[1]);
            (fds[0], orig)
        };

        thread::Builder::new()
            .name(format!("bern-logs-{target}"))
            .spawn(move || {
                let mut buf = [0u8; 4096];
                let mut pending = Vec::new();
                loop {
                    // SAFETY: `read_fd` is owned by this thread and `buf` is writable.
                    let n = unsafe { libc::read(read_fd, buf.as_mut_ptr().cast(), buf.len()) };
                    if n <= 0 {
                        if n < 0
                            && std::io::Error::last_os_error().kind()
                                == std::io::ErrorKind::Interrupted
                        {
                            continue;
                        }
                        break;
                    }
                    let chunk = &buf[..n as usize];
                    if orig_fd >= 0 {
                        let mut written = 0usize;
                        while written < chunk.len() {
                            // SAFETY: `orig_fd` is valid and `chunk[written..]` is readable.
                            let w = unsafe {
                                libc::write(
                                    orig_fd,
                                    chunk[written..].as_ptr().cast(),
                                    chunk.len() - written,
                                )
                            };
                            if w <= 0 {
                                break;
                            }
                            written += w as usize;
                        }
                    }
                    emit_lines(&mut pending, chunk, level, target);
                }
                if !pending.is_empty() {
                    let text = String::from_utf8_lossy(&pending).into_owned();
                    if !text.is_empty() {
                        record(level, Source::Stdio, target, text);
                    }
                }
                // SAFETY: descriptors are owned exclusively by this reader thread.
                unsafe {
                    libc::close(read_fd);
                    if orig_fd >= 0 {
                        libc::close(orig_fd);
                    }
                }
            })
            .map_err(|error| {
                // SAFETY: thread failed to start; release owned descriptors.
                unsafe {
                    libc::close(read_fd);
                    if orig_fd >= 0 {
                        libc::close(orig_fd);
                    }
                }
                guard.store(false, Ordering::Release);
                CommandError::new(
                    "stdio_capture_failed",
                    format!("cannot start {target} capture thread: {error}"),
                )
            })?;
        Ok(())
    }

    pub fn enable_stdio_capture(capture: StdioCapture) -> Result<(), CommandError> {
        if capture.stderr {
            install_fd(2, &STDERR_INSTALLED, Level::Warn, "stderr")?;
        }
        if capture.stdout {
            install_fd(1, &STDOUT_INSTALLED, Level::Info, "stdout")?;
        }
        Ok(())
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::ffi::{c_int, c_uint, c_void};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread;

    const O_BINARY: c_int = 0x8000;

    unsafe extern "C" {
        fn _pipe(pfds: *mut c_int, psize: c_uint, textmode: c_int) -> c_int;
        fn _dup(fd: c_int) -> c_int;
        fn _dup2(fd1: c_int, fd2: c_int) -> c_int;
        fn _read(fd: c_int, buffer: *mut c_void, count: c_uint) -> c_int;
        fn _write(fd: c_int, buffer: *const c_void, count: c_uint) -> c_int;
        fn _close(fd: c_int) -> c_int;
    }

    static STDERR_INSTALLED: AtomicBool = AtomicBool::new(false);
    static STDOUT_INSTALLED: AtomicBool = AtomicBool::new(false);

    fn install_fd(
        fd: c_int,
        guard: &AtomicBool,
        level: Level,
        target: &'static str,
    ) -> Result<(), CommandError> {
        if guard.swap(true, Ordering::AcqRel) {
            return Ok(());
        }
        // SAFETY: CRT `_dup`, `_pipe`, `_dup2`, and `_close` operate on valid
        // descriptors; on GUI-subsystem processes without a console, `_dup` may
        // return `-1`, in which case we still redirect `fd` to the pipe.
        let (read_fd, orig_fd) = unsafe {
            let orig = _dup(fd);
            let mut fds = [-1 as c_int; 2];
            if _pipe(fds.as_mut_ptr(), 16 * 1024, O_BINARY) != 0 {
                if orig >= 0 {
                    _close(orig);
                }
                guard.store(false, Ordering::Release);
                return Err(CommandError::new(
                    "stdio_capture_failed",
                    format!("cannot create pipe for {target}"),
                ));
            }
            if _dup2(fds[1], fd) != 0 {
                _close(fds[0]);
                _close(fds[1]);
                if orig >= 0 {
                    _close(orig);
                }
                guard.store(false, Ordering::Release);
                return Err(CommandError::new(
                    "stdio_capture_failed",
                    format!("cannot redirect {target}"),
                ));
            }
            _close(fds[1]);
            (fds[0], orig)
        };

        thread::Builder::new()
            .name(format!("bern-logs-{target}"))
            .spawn(move || {
                let mut buf = [0u8; 4096];
                let mut pending = Vec::new();
                loop {
                    // SAFETY: `read_fd` is owned by this thread and `buf` is writable.
                    let n = unsafe { _read(read_fd, buf.as_mut_ptr().cast(), buf.len() as c_uint) };
                    if n <= 0 {
                        break;
                    }
                    let chunk = &buf[..n as usize];
                    if orig_fd >= 0 {
                        let mut written = 0usize;
                        while written < chunk.len() {
                            // SAFETY: `orig_fd` is valid and slice is readable.
                            let w = unsafe {
                                _write(
                                    orig_fd,
                                    chunk[written..].as_ptr().cast(),
                                    (chunk.len() - written) as c_uint,
                                )
                            };
                            if w <= 0 {
                                break;
                            }
                            written += w as usize;
                        }
                    }
                    emit_lines(&mut pending, chunk, level, target);
                }
                if !pending.is_empty() {
                    let text = String::from_utf8_lossy(&pending).into_owned();
                    if !text.is_empty() {
                        record(level, Source::Stdio, target, text);
                    }
                }
                // SAFETY: descriptors are owned exclusively by this reader thread.
                unsafe {
                    _close(read_fd);
                    if orig_fd >= 0 {
                        _close(orig_fd);
                    }
                }
            })
            .map_err(|error| {
                // SAFETY: thread failed to start; release owned descriptors.
                unsafe {
                    _close(read_fd);
                    if orig_fd >= 0 {
                        _close(orig_fd);
                    }
                }
                guard.store(false, Ordering::Release);
                CommandError::new(
                    "stdio_capture_failed",
                    format!("cannot start {target} capture thread: {error}"),
                )
            })?;
        Ok(())
    }

    pub fn enable_stdio_capture(capture: StdioCapture) -> Result<(), CommandError> {
        if capture.stderr {
            install_fd(2, &STDERR_INSTALLED, Level::Warn, "stderr")?;
        }
        if capture.stdout {
            install_fd(1, &STDOUT_INSTALLED, Level::Info, "stdout")?;
        }
        Ok(())
    }
}

#[cfg(not(any(unix, windows)))]
mod imp {
    use super::*;

    pub fn enable_stdio_capture(_capture: StdioCapture) -> Result<(), CommandError> {
        Err(CommandError::new(
            "platform_unavailable",
            "stdio capture is not available on this platform",
        ))
    }
}

/// Redirect process `stderr` and/or `stdout` so lines written directly to those
/// file descriptors (for example by C/C++ libraries or `eprintln!`) are copied
/// into `bern::logs` while still forwarding to the original terminal descriptor.
///
/// Calling this multiple times is idempotent. Returns `platform_unavailable`
/// on WebAssembly.
pub fn enable_stdio_capture(capture: StdioCapture) -> Result<(), CommandError> {
    imp::enable_stdio_capture(capture)
}
