mod child;

fn helper() -> u8 {
    1
}

pub fn exported() -> u8 {
    helper()
}

const LIMIT: u8 = 3;

pub fn limit() -> u8 {
    LIMIT
}

#[derive(Debug)]
struct Used;

pub fn used() -> Used {
    Used
}

fn _ignored() {}

fn main() {}

// fn commented() {}
pub const TEXT: &str = "fn quoted() {}";

// Used only by the module in the other file.
fn shared() -> u8 {
    3
}

#[allow(dead_code)]
fn kept_on_purpose() {}

pub fn run() -> u8 {
    child::go()
}

#[cfg_attr(not(feature = "full"), allow(dead_code))]
fn kept_in_some_builds() {}

mod other_builds {
    #![cfg_attr(all(unix, not(loom)), expect(dead_code, reason = "used by other builds"))]
    fn helper() {}
}

fn open(path: &str) -> usize {
    path.len()
}

fn copy(from: &str, to: &str) -> usize {
    from.len() + to.len()
}

const FLAG: u8 = 1;

static NAME: &str = "n";

struct Hooks {
    open: fn(&str) -> usize,
    copy: fn(&str, &str) -> usize,
    flag: u8,
    name: &'static str,
}

pub fn hooks() -> Hooks {
    Hooks { open, copy, flag: FLAG, name: NAME }
}

mod nested {
    fn close(fd: u8) -> u8 {
        fd
    }

    const LEVEL: u8 = 2;

    pub struct Table {
        pub close: fn(u8) -> u8,
        pub level: u8,
    }

    pub fn table() -> Table {
        let level = LEVEL;
        Table { close, level }
    }
}

enum Event {
    Read { read: fn() -> u8 },
}

fn read() -> u8 {
    0
}

pub fn event() -> Event {
    Event::Read { read }
}

fn flush() {}

struct Sink {
    flush: fn(),
}

pub fn sink() -> impl Fn() -> Sink {
    || {
        fn seek() {}
        struct Inner {
            seek: fn(),
        }
        let _ = Inner { seek };
        Sink { flush }
    }
}

#[derive(serde::Deserialize)]
#[serde(default = "crate::default_config")]
struct Config {
    #[serde(default = "default_port", skip_serializing_if = "is_zero")]
    port: u16,
    #[serde(deserialize_with = "self::parse_name", serialize_with = "format_name")]
    name: String,
    #[serde(with = "wire")]
    wire: u8,
}

fn default_port() -> u16 {
    8080
}

fn is_zero(value: &u16) -> bool {
    *value == 0
}

fn parse_name() {}

fn format_name() {}

fn default_config() -> Config {
    todo!()
}

mod wire {
    pub fn serialize() {}
}

extern "C" {
    fn objc_msgSend();
}

macro_rules! send {
    ($obj:expr) => {
        objc_msgSend as unsafe extern "C" fn()
    };
}

pub fn dispatch() {
    let _ = send!(1);
}

// Used by the build without tests alone.
fn started() {}

#[cfg(not(test))]
pub fn start() {
    started();
}

// Named by a macro of another crate inside one that expands.
const NO: &str = "no";
const LAST: &str = "last";

pub fn reply(_: Vec<u8>) {}

pub fn answers() {
    reply(vec![json!(false), json!(NO)]);
    assert_eq!(1, json!([false, LAST]));
}

#[some_macro(section)]
const PLACED: &str = "placed";

#[cfg(test)]
mod tests {
    fn prepared() {}

    #[test]
    fn t() {
        prepared();
    }
}

// Given to a macro of this crate whose expansion calls one of another.
macro_rules! wrap {
    ($($t:tt)*) => {
        somewhere::outside! { $($t)* }
    };
}

fn wrapped() {}

wrap! {
    fn wraps() {
        wrapped()
    }
}

// Read by a name that a macro of another crate joins.
const ROCKET_A: &str = "/a";

pub fn routes() {
    somewhere::paste! { [<ROCKET_ a>]; }
}

// Captured by the format string of a derive of another crate.
const MSG: &str = "failed";

#[derive(Error)]
#[error("{MSG}")]
pub struct Failed;

// Used only by code that the configuration leaves out, and by its tests.
pub(crate) fn only_with_a_feature() {}

#[cfg(feature = "full")]
mod full {
    pub fn go() {
        crate::only_with_a_feature();
    }
}

#[cfg(test)]
mod feature_tests {
    #[test]
    fn calls() {
        super::only_with_a_feature();
    }
}

fn only_on_windows() {}

#[cfg(windows)]
pub fn windows_entry() {
    only_on_windows();
}
