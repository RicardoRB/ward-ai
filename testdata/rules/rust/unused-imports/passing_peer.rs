use super::Arc;

pub fn shared_value() -> usize {
    Arc::new(7usize).as_ref().to_owned()
}
