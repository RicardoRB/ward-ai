//! What `ward format` decides about a file, free of I/O: the settings of a file, how its layout is
//! applied to the formatted text, and the ports to the files.

mod layouts;
mod ports;
mod settings;

pub use layouts::{apply, byte_order_mark, first_different_line, line_ending_of};
pub use ports::{FormatExclusions, FormatTarget, FormatTargets, SourceReader, SourceSink, SourceText};
pub use settings::{ByteOrderMark, FormatLayout, FormatSettings, LineEnding};
