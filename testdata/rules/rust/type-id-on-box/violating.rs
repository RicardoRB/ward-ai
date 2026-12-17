use std::any::{Any, TypeId};

pub fn kind(value: Box<dyn Any>) -> TypeId {
    value.type_id()
}

pub fn kind_of_ref(value: &Box<dyn Any>) -> TypeId {
    value.type_id()
}
