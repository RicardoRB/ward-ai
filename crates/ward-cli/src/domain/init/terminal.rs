//! The port of the init wizard's raw-key menus: a terminal session that reads single key bytes.

/// Opens a raw-key session on the input.
pub trait RawTerminal {
    /// The session, or `None` when the input is not a terminal.
    fn open(&self) -> Option<Box<dyn RawSession>>;
}

/// An open raw-key session; dropping it restores the terminal mode.
pub trait RawSession {
    /// One key byte, or `None` at the end of the input.
    fn read(&mut self) -> Option<u8>;
}

/// No raw terminal: the wizard asks its line questions.
pub struct NoRawTerminal;

impl RawTerminal for NoRawTerminal {
    fn open(&self) -> Option<Box<dyn RawSession>> {
        None
    }
}
