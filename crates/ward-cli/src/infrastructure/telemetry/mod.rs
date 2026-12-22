//! The adapters of telemetry: the file that keeps the answer, the hand-over to another process and
//! the transport of the events.

mod consent_file;
mod detached;
mod service;

pub use consent_file::{random_id, FileConsentStore};
pub use detached::DetachedEventSink;
pub use service::ServiceEventSink;
