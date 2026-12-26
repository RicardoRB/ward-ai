use std::collections::{HashMap, VecDeque};

enum Value {
    Null,
    Object(HashMap<String, Value>),
}

impl Value {
    fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Object(fields) => fields.get(key),
            Value::Null => None,
        }
    }
}

struct Registry {
    items: Vec<u8>,
}

impl Registry {
    fn get(&self, at: usize) -> Option<&u8> {
        self.items.get(at)
    }
}

fn json(value: &Value, registry: &Registry) -> bool {
    value.get("name").is_some() || registry.get(1).is_none()
}

fn unresolved(value: serde_json::Value) -> bool {
    value.get("name").is_some()
}

fn used(map: &HashMap<String, u8>, key: &str) -> Option<u8> {
    let found = map.get(key).copied();
    let text = "map.get(key).is_some()";
    let _ = text;
    found
}

struct Window<'a> {
    items: &'a [u8],
}

fn in_bounds(items: &[u8], list: &Vec<u8>, array: [u8; 3], queue: &VecDeque<u8>, window: &Window<'_>, at: usize) -> bool {
    items.get(at).is_some()
        && list.get(at).is_none()
        && array.get(at).is_some()
        && queue.get(at).is_some()
        && window.items.get(at).is_none()
}
