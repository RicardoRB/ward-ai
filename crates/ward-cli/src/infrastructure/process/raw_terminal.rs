//! The POSIX adapter of the raw-key port: standard input out of canonical mode, without echo and
//! signals, so the menu reads each key and Ctrl-C as a byte, as 0.12.x's `PosixRawTerminal`.

use crate::domain::init::terminal::{RawSession, RawTerminal};
#[cfg(unix)]
use std::io::Read;

pub struct PosixRawTerminal;

impl RawTerminal for PosixRawTerminal {
    #[cfg(unix)]
    fn open(&self) -> Option<Box<dyn RawSession>> {
        use rustix::termios::{tcgetattr, tcsetattr, LocalModes, OptionalActions, SpecialCodeIndex};
        let stdin = std::io::stdin();
        if !rustix::termios::isatty(&stdin) {
            return None;
        }
        let saved = tcgetattr(&stdin).inspect_err(|_| log::debug!("event=raw-terminal status=unavailable reason=tcgetattr")).ok()?;
        let mut raw = saved.clone();
        raw.local_modes.remove(LocalModes::ICANON | LocalModes::ECHO | LocalModes::ISIG);
        raw.special_codes[SpecialCodeIndex::VMIN] = 1;
        raw.special_codes[SpecialCodeIndex::VTIME] = 0;
        tcsetattr(&stdin, OptionalActions::Now, &raw).inspect_err(|_| log::debug!("event=raw-terminal status=unavailable reason=tcsetattr")).ok()?;
        Some(Box::new(PosixSession { saved }))
    }

    #[cfg(not(unix))]
    fn open(&self) -> Option<Box<dyn RawSession>> {
        None
    }
}

#[cfg(unix)]
struct PosixSession {
    saved: rustix::termios::Termios,
}

#[cfg(unix)]
impl RawSession for PosixSession {
    fn read(&mut self) -> Option<u8> {
        // The same buffered stdin as the line questions, so typed-ahead keys are not lost.
        let mut key = [0_u8; 1];
        match std::io::stdin().lock().read(&mut key) {
            Ok(1) => Some(key[0]),
            _ => None,
        }
    }
}

#[cfg(unix)]
impl Drop for PosixSession {
    fn drop(&mut self) {
        if rustix::termios::tcsetattr(std::io::stdin(), rustix::termios::OptionalActions::Now, &self.saved).is_err() {
            log::warn!("event=raw-terminal status=not-restored");
        }
    }
}
