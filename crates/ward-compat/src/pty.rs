//! A pseudo-terminal that a driver attaches to a process, so a raw-key menu sees a TTY.

use rustix::fs::{Mode, OFlags};
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
use std::fs::File;
use std::io::{self, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// How often the output and the exit of a process are polled.
const POLL_INTERVAL: Duration = Duration::from_millis(25);
/// How long the output of an exited process is given to arrive.
const EXIT_DRAIN: Duration = Duration::from_millis(200);

/// The text the reader thread collected; a thread that panicked while holding the lock left
/// valid text behind, so a poisoned lock is read as it is.
fn locked(output: &Mutex<String>) -> MutexGuard<'_, String> {
    output.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The master side of a pseudo-terminal, with everything the process wrote kept as text.
pub struct Pty {
    master: File,
    slave: File,
    output: Arc<Mutex<String>>,
}

impl Pty {
    /// Opens a pseudo-terminal and starts reading its output.
    ///
    /// # Errors
    /// When the system cannot give a pseudo-terminal.
    pub fn open() -> io::Result<Pty> {
        let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY)?;
        grantpt(&master)?;
        unlockpt(&master)?;
        let name = ptsname(&master, Vec::new())?;
        let slave = rustix::fs::open(name.as_c_str(), OFlags::RDWR | OFlags::NOCTTY, Mode::empty())?;
        let master = File::from(master);
        let output = Arc::new(Mutex::new(String::new()));
        let mut reader = master.try_clone()?;
        let sink = Arc::clone(&output);
        thread::spawn(move || {
            let mut buffer = [0_u8; 4096];
            while let Ok(read) = reader.read(&mut buffer) {
                if read == 0 {
                    break;
                }
                locked(&sink).push_str(&String::from_utf8_lossy(&buffer[..read]));
            }
        });
        Ok(Pty { master, slave: File::from(slave), output })
    }

    /// Starts `command` with the pseudo-terminal as its standard input, output and error.
    ///
    /// # Errors
    /// When the slave cannot be cloned or the process cannot start.
    pub fn spawn(&self, command: &mut Command) -> io::Result<Child> {
        let clone = || self.slave.try_clone().map(Stdio::from);
        command.stdin(clone()?).stdout(clone()?).stderr(clone()?).spawn()
    }

    /// Types `bytes`.
    ///
    /// # Errors
    /// When the terminal cannot be written.
    pub fn write(&self, bytes: &[u8]) -> io::Result<()> {
        (&self.master).write_all(bytes)
    }

    /// Everything the process printed so far.
    pub fn output(&self) -> String {
        locked(&self.output).clone()
    }

    /// Waits until the output so far contains `needle`.
    ///
    /// # Errors
    /// When `timeout` passes, or the process exits, before it shows.
    pub fn await_output(&self, child: &mut Child, needle: &str, timeout: Duration) -> io::Result<()> {
        let deadline = Instant::now() + timeout;
        while !self.output().contains(needle) {
            let exited = child.try_wait()?.is_some();
            if exited {
                thread::sleep(EXIT_DRAIN);
            }
            if exited || Instant::now() > deadline {
                return if self.output().contains(needle) {
                    Ok(())
                } else {
                    Err(io::Error::other(format!("waiting for {needle:?}; terminal output so far:\n{}", self.output())))
                };
            }
            thread::sleep(POLL_INTERVAL);
        }
        Ok(())
    }

    /// Waits until the process exits.
    ///
    /// # Errors
    /// When it is still running after `timeout`.
    pub fn await_exit(&self, child: &mut Child, timeout: Duration) -> io::Result<i32> {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(status) = child.try_wait()? {
                return Ok(status.code().unwrap_or(-1));
            }
            if Instant::now() >= deadline {
                return Err(io::Error::other(format!("the process is still running; terminal output so far:\n{}", self.output())));
            }
            thread::sleep(POLL_INTERVAL);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shell(pty: &Pty, script: &str) -> Child {
        pty.spawn(Command::new("sh").args(["-c", script])).expect("spawn sh")
    }

    #[test]
    fn output_is_awaited_until_it_shows_or_the_process_ends_without_it() {
        let pty = Pty::open().expect("pty");
        let mut child = shell(&pty, "sleep 0.2; printf ready; sleep 5");
        pty.await_output(&mut child, "ready", Duration::from_secs(10)).expect("ready shows");
        child.kill().expect("kill");
        child.wait().expect("the killed child ends");

        let pty = Pty::open().expect("pty");
        let mut child = shell(&pty, "printf other");
        let error = pty.await_output(&mut child, "ready", Duration::from_secs(10)).expect_err("the process ends without it");
        assert!(error.to_string().starts_with("waiting for \"ready\""), "{error}");
        assert_eq!(pty.await_exit(&mut child, Duration::from_secs(10)).expect("exit"), 0);
    }

    #[test]
    fn a_process_still_running_after_the_timeout_is_reported() {
        let pty = Pty::open().expect("pty");
        let mut child = shell(&pty, "sleep 5");
        assert!(pty.await_output(&mut child, "ready", Duration::from_millis(100)).is_err());
        assert!(pty.await_exit(&mut child, Duration::from_millis(100)).is_err());
        child.kill().expect("kill");
        child.wait().expect("the killed child ends");
    }
}
