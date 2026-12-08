//! A pseudo-terminal that a driver attaches to a process, so a raw-key menu sees a TTY.

use rustix::fs::{Mode, OFlags};
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
use std::fs::File;
use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// The master side of a pseudo-terminal, with everything the process wrote kept as text.
pub struct Pty {
    master: File,
    slave: File,
    output: Arc<Mutex<String>>,
}

impl Pty {
    /// Opens a pseudo-terminal and starts reading its output.
    ///
    /// # Panics
    /// When the system cannot give a pseudo-terminal.
    pub fn open() -> Pty {
        let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).expect("open a pseudo-terminal");
        grantpt(&master).expect("grant the pseudo-terminal");
        unlockpt(&master).expect("unlock the pseudo-terminal");
        let name = ptsname(&master, Vec::new()).expect("the slave name");
        let slave = rustix::fs::open(name.as_c_str(), OFlags::RDWR | OFlags::NOCTTY, Mode::empty()).expect("open the slave");
        let master = File::from(master);
        let output = Arc::new(Mutex::new(String::new()));
        let mut reader = master.try_clone().expect("clone the master");
        let sink = Arc::clone(&output);
        thread::spawn(move || {
            let mut buffer = [0_u8; 4096];
            while let Ok(read) = reader.read(&mut buffer) {
                if read == 0 {
                    break;
                }
                sink.lock().expect("the output").push_str(&String::from_utf8_lossy(&buffer[..read]));
            }
        });
        Pty { master, slave: File::from(slave), output }
    }

    /// Starts `command` with the pseudo-terminal as its standard input, output and error.
    pub fn spawn(&self, command: &mut Command) -> Child {
        let clone = |file: &File| Stdio::from(file.try_clone().expect("clone the slave"));
        command.stdin(clone(&self.slave)).stdout(clone(&self.slave)).stderr(clone(&self.slave)).spawn().expect("start the process")
    }

    /// Types `bytes`.
    pub fn write(&self, bytes: &[u8]) {
        (&self.master).write_all(bytes).expect("write to the terminal");
    }

    /// Everything the process printed so far.
    pub fn output(&self) -> String {
        self.output.lock().expect("the output").clone()
    }

    /// Waits until the output so far contains `needle`.
    ///
    /// # Panics
    /// When `timeout` passes, or the process exits, before it shows.
    pub fn await_output(&self, child: &mut Child, needle: &str, timeout: Duration) {
        let deadline = Instant::now() + timeout;
        while !self.output().contains(needle) {
            let exited = child.try_wait().expect("poll the process").is_some();
            if exited {
                thread::sleep(Duration::from_millis(200));
            }
            if exited || Instant::now() > deadline {
                assert!(self.output().contains(needle), "waiting for {needle:?}; terminal output so far:\n{}", self.output());
            }
            thread::sleep(Duration::from_millis(25));
        }
    }

    /// Waits until the process exits.
    ///
    /// # Panics
    /// When it is still running after `timeout`.
    pub fn await_exit(&self, child: &mut Child, timeout: Duration) -> i32 {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(status) = child.try_wait().expect("poll the process") {
                return status.code().unwrap_or(-1);
            }
            assert!(Instant::now() < deadline, "the process is still running; terminal output so far:\n{}", self.output());
            thread::sleep(Duration::from_millis(25));
        }
    }
}
