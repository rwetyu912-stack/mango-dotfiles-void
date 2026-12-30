use std::fs::File;
use std::io::ErrorKind;
use std::os::unix::io::FromRawFd;
use std::os::unix::process::ExitStatusExt;
use std::process::{Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

/// Jalankan perintah asinkron dengan stdout+stderr digabung ke satu pipe.
/// Chunk dan hasil akhir dikirim balik ke main context GLib lewat callback.
pub fn spawn(
    task_id: u64,
    argv: Vec<String>,
    timeout_sec: i32,
    stream: bool,
    on_chunk: fn(u64, String),
    on_done: fn(u64, i32, String),
) {
    if argv.is_empty() {
        deliver_done(task_id, 127, String::new(), on_done);
        return;
    }
    let _ = std::thread::Builder::new()
        .name("ryumart-exec".into())
        .spawn(move || worker(task_id, argv, timeout_sec, stream, on_chunk, on_done));
}

fn deliver_done(task_id: u64, code: i32, out: String, on_done: fn(u64, i32, String)) {
    gtk4::glib::MainContext::default().invoke(move || on_done(task_id, code, out));
}

fn worker(
    task_id: u64,
    argv: Vec<String>,
    timeout_sec: i32,
    stream: bool,
    on_chunk: fn(u64, String),
    on_done: fn(u64, i32, String),
) {
    let mut fds = [0i32; 2];
    if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) } != 0 {
        deliver_done(task_id, 127, String::new(), on_done);
        return;
    }
    let read_fd = fds[0];
    let write_fd = fds[1];
    let dup_w = unsafe { libc::dup(write_fd) };
    if dup_w < 0 {
        unsafe {
            libc::close(read_fd);
            libc::close(write_fd);
        }
        deliver_done(task_id, 127, String::new(), on_done);
        return;
    }
    let read_file = unsafe { File::from_raw_fd(read_fd) };
    let out_stdio = unsafe { Stdio::from_raw_fd(dup_w) };
    let err_stdio = unsafe { Stdio::from_raw_fd(write_fd) };

    let mut cmd = Command::new(&argv[0]);
    cmd.args(&argv[1..])
        .env("LC_ALL", "C.UTF-8")
        .env("LANG", "C.UTF-8")
        .stdin(Stdio::null())
        .stdout(out_stdio)
        .stderr(err_stdio);
    let spawn_res = cmd.spawn();
    drop(cmd);

    let mut child = match spawn_res {
        Ok(c) => c,
        Err(_) => {
            drop(read_file);
            deliver_done(task_id, 127, String::new(), on_done);
            return;
        }
    };

    let mut read_file = Some(read_file);
    let start = Instant::now();
    let mut out: Vec<u8> = Vec::new();
    let mut eof = false;
    let mut reaped = false;
    let mut status: Option<ExitStatus> = None;
    let mut timed_out = false;
    let mut kill_at: Option<Instant> = None;

    loop {
        if eof && reaped {
            break;
        }
        if !eof {
            let mut pfd = libc::pollfd {
                fd: read_fd,
                events: libc::POLLIN,
                revents: 0,
            };
            let pr = unsafe { libc::poll(&mut pfd, 1, 100) };
            if pr > 0 && (pfd.revents & (libc::POLLIN | libc::POLLHUP | libc::POLLERR)) != 0 {
                let mut buf = [0u8; 4096];
                let n = unsafe {
                    libc::read(
                        read_fd,
                        buf.as_mut_ptr() as *mut libc::c_void,
                        buf.len(),
                    )
                };
                if n > 0 {
                    let chunk = &buf[..n as usize];
                    out.extend_from_slice(chunk);
                    if stream {
                        let text = String::from_utf8_lossy(chunk).into_owned();
                        gtk4::glib::MainContext::default().invoke(move || on_chunk(task_id, text));
                    }
                } else if n == 0 {
                    eof = true;
                    read_file = None;
                } else {
                    let err = std::io::Error::last_os_error();
                    if err.kind() != ErrorKind::Interrupted && err.kind() != ErrorKind::WouldBlock
                    {
                        eof = true;
                        read_file = None;
                    }
                }
            } else if pr == 0 && reaped {
                // Child sudah selesai dan tidak ada data siap dibaca; jangan menunggu fd yang dipegang proses lain.
                eof = true;
                read_file = None;
            }
        } else {
            std::thread::sleep(Duration::from_millis(20));
        }

        if !reaped {
            match child.try_wait() {
                Ok(Some(st)) => {
                    reaped = true;
                    status = Some(st);
                }
                Ok(None) => {}
                Err(_) => {
                    reaped = true;
                    status = None;
                }
            }
        }

        if !reaped
            && timeout_sec > 0
            && !timed_out
            && start.elapsed() >= Duration::from_secs(timeout_sec as u64)
        {
            timed_out = true;
            unsafe {
                libc::kill(child.id() as i32, libc::SIGTERM);
            }
            kill_at = Some(Instant::now() + Duration::from_millis(250));
        }
        if timed_out && !reaped {
            if let Some(at) = kill_at {
                if Instant::now() >= at {
                    let _ = child.kill();
                    kill_at = None;
                }
            }
        }
    }
    drop(read_file);

    let mut code = match status {
        Some(st) => {
            if let Some(c) = st.code() {
                c
            } else if let Some(sig) = st.signal() {
                128 + sig
            } else {
                1
            }
        }
        None => 1,
    };
    if timed_out && code == 0 {
        code = 124;
    }
    let text = String::from_utf8_lossy(&out).into_owned();
    deliver_done(task_id, code, text, on_done);
}
