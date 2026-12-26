use std::ops::Index;

struct Value {
    ok: bool,
}

impl Index<&str> for Value {
    type Output = Value;

    fn index(&self, _key: &str) -> &Value {
        self
    }
}

impl PartialEq<bool> for Value {
    fn eq(&self, other: &bool) -> bool {
        self.ok == *other
    }
}

impl std::fmt::Debug for Value {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "{}", self.ok)
    }
}

fn json(v: Value) {
    assert_eq!(v["ok"], true);
    assert_ne!(false, v["ok"]);
}

fn unresolved(v: serde_json::Value) {
    assert_eq!(v["ok"], true);
    assert_ne!(v["ok"], false);
}

fn other(done: bool, count: u8) {
    assert!(done);
    assert_eq!(done, done);
    assert_eq!(count, 1);
}
