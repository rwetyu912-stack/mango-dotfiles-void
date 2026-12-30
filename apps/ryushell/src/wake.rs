use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

pub fn create() -> io::Result<OwnedFd> {
    let fd = unsafe { libc::eventfd(0, libc::EFD_NONBLOCK | libc::EFD_CLOEXEC) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: fd baru dari eventfd dan belum dipakai pihak lain.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

pub fn notify(fd: &OwnedFd) {
    let one: u64 = 1;
    let _ = unsafe {
        libc::write(
            fd.as_raw_fd(),
            (&one as *const u64).cast(),
            std::mem::size_of::<u64>(),
        )
    };
}

pub fn drain(fd: &OwnedFd) {
    let mut value = 0u64;
    loop {
        let n = unsafe {
            libc::read(
                fd.as_raw_fd(),
                (&mut value as *mut u64).cast(),
                std::mem::size_of::<u64>(),
            )
        };
        if n != std::mem::size_of::<u64>() as isize {
            break;
        }
    }
}
