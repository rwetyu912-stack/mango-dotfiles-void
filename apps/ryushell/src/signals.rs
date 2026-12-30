use std::os::fd::{AsRawFd, OwnedFd};
use std::sync::atomic::{AtomicI32, Ordering};

use crate::wake;

static SIGNAL_FD: AtomicI32 = AtomicI32::new(-1);
static PENDING: AtomicI32 = AtomicI32::new(0);

extern "C" fn on_signal(sig: libc::c_int) {
    PENDING.store(sig, Ordering::SeqCst);
    let fd = SIGNAL_FD.load(Ordering::Relaxed);
    if fd >= 0 {
        let one: u64 = 1;
        // write() async-signal-safe; eventfd nonblocking jadi nggak mungkin block di handler.
        let _ = unsafe { libc::write(fd, (&one as *const u64).cast(), std::mem::size_of::<u64>()) };
    }
}

/// Pasang handler SIGINT/SIGTERM (exit) dan SIGHUP/SIGUSR1 (reload config).
pub fn install() -> Result<OwnedFd, String> {
    let fd = wake::create().map_err(|e| format!("gagal bikin eventfd sinyal: {e}"))?;
    SIGNAL_FD.store(fd.as_raw_fd(), Ordering::SeqCst);

    for sig in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP, libc::SIGUSR1] {
        // SAFETY: sigaction diisi lengkap sebelum dipasang; handler cuma pakai atomic + write.
        unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = on_signal as *const () as libc::sighandler_t;
            action.sa_flags = libc::SA_RESTART;
            libc::sigemptyset(&mut action.sa_mask);
            if libc::sigaction(sig, &action, std::ptr::null_mut()) != 0 {
                return Err(format!(
                    "gagal pasang handler sinyal {sig}: {}",
                    std::io::Error::last_os_error()
                ));
            }
        }
    }
    Ok(fd)
}

pub fn take_pending() -> i32 {
    PENDING.swap(0, Ordering::SeqCst)
}
