use std::env;
use std::ffi::CString;
use std::io;
use std::os::fd::RawFd;
use std::ptr;

pub struct Pty {
    master: RawFd,
    child: libc::pid_t,
}

impl Pty {
    pub fn spawn(
        cols: usize,
        rows: usize,
        pixel_w: u16,
        pixel_h: u16,
        command: &[String],
        cwd: Option<&str>,
    ) -> io::Result<Self> {
        let shell = env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_string());
        let program = if command.is_empty() {
            shell.clone()
        } else {
            command[0].clone()
        };
        let args: Vec<String> = if command.is_empty() {
            vec![shell]
        } else {
            command.to_vec()
        };

        let c_program = CString::new(program)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "invalid program"))?;
        let c_cwd = cwd.map(CString::new).transpose().map_err(|_| {
            io::Error::new(io::ErrorKind::InvalidInput, "invalid working directory")
        })?;
        let c_args: Vec<CString> = args
            .iter()
            .map(|a| CString::new(a.as_str()))
            .collect::<Result<_, _>>()
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "invalid argument"))?;
        let mut argv: Vec<*const libc::c_char> = c_args.iter().map(|a| a.as_ptr()).collect();
        argv.push(ptr::null());

        let term_key = c"TERM";
        let term_val = c"xterm-256color";
        let color_key = c"COLORTERM";
        let color_val = c"truecolor";

        let ws = libc::winsize {
            ws_row: rows.max(1) as u16,
            ws_col: cols.max(1) as u16,
            ws_xpixel: pixel_w,
            ws_ypixel: pixel_h,
        };

        let mut master: libc::c_int = -1;
        let pid = unsafe {
            libc::forkpty(
                &mut master,
                ptr::null_mut(),
                ptr::null_mut(),
                &ws as *const libc::winsize,
            )
        };
        if pid < 0 {
            return Err(io::Error::last_os_error());
        }
        if pid == 0 {
            unsafe {
                if let Some(dir) = c_cwd.as_ref() {
                    if libc::chdir(dir.as_ptr()) != 0 {
                        libc::_exit(126);
                    }
                }
                libc::setenv(term_key.as_ptr(), term_val.as_ptr(), 1);
                libc::setenv(color_key.as_ptr(), color_val.as_ptr(), 1);
                libc::setenv(c"TERM_PROGRAM".as_ptr(), c"ryuway".as_ptr(), 1);
                libc::setenv(c"RYUWAY_GRAPHICS".as_ptr(), c"kitty".as_ptr(), 1);
                libc::setenv(
                    c"TERM_PROGRAM_VERSION".as_ptr(),
                    concat!(env!("CARGO_PKG_VERSION"), "\0").as_ptr() as *const libc::c_char,
                    1,
                );
                libc::execvp(c_program.as_ptr(), argv.as_ptr());
                libc::_exit(127);
            }
        }

        unsafe {
            let flags = libc::fcntl(master, libc::F_GETFL);
            if flags >= 0 {
                libc::fcntl(master, libc::F_SETFL, flags | libc::O_NONBLOCK);
            }
            let fdflags = libc::fcntl(master, libc::F_GETFD);
            if fdflags >= 0 {
                libc::fcntl(master, libc::F_SETFD, fdflags | libc::FD_CLOEXEC);
            }
        }

        Ok(Self { master, child: pid })
    }

    pub fn fd(&self) -> RawFd {
        self.master
    }

    /// Returns Ok(None) when there is no data right now, Ok(Some(0)) on EOF.
    pub fn read(&mut self, buf: &mut [u8]) -> io::Result<Option<usize>> {
        loop {
            let n = unsafe { libc::read(self.master, buf.as_mut_ptr() as *mut _, buf.len()) };
            if n > 0 {
                return Ok(Some(n as usize));
            }
            if n == 0 {
                return Ok(Some(0));
            }
            let err = io::Error::last_os_error();
            match err.raw_os_error() {
                Some(libc::EINTR) => continue,
                Some(libc::EAGAIN) => return Ok(None),
                Some(libc::EIO) => return Ok(Some(0)),
                _ => return Err(err),
            }
        }
    }

    pub fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        loop {
            let n = unsafe { libc::write(self.master, data.as_ptr() as *const _, data.len()) };
            if n >= 0 {
                return Ok(n as usize);
            }
            let err = io::Error::last_os_error();
            if err.raw_os_error() == Some(libc::EINTR) {
                continue;
            }
            return Err(err);
        }
    }

    pub fn resize(
        &mut self,
        cols: usize,
        rows: usize,
        pixel_w: u16,
        pixel_h: u16,
    ) -> io::Result<()> {
        let ws = libc::winsize {
            ws_row: rows.max(1) as u16,
            ws_col: cols.max(1) as u16,
            ws_xpixel: pixel_w,
            ws_ypixel: pixel_h,
        };
        let r = unsafe { libc::ioctl(self.master, libc::TIOCSWINSZ, &ws) };
        if r < 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }
}

impl Drop for Pty {
    fn drop(&mut self) {
        unsafe {
            libc::close(self.master);
            if self.child > 0 {
                libc::kill(self.child, libc::SIGHUP);
                let mut status = 0;
                libc::waitpid(self.child, &mut status, libc::WNOHANG);
            }
        }
    }
}
