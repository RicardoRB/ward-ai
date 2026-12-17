use std::any::{Any, TypeId};

pub fn contents(value: Box<dyn Any>) -> TypeId {
    (*value).type_id()
}

pub fn borrowed(value: &dyn Any) -> TypeId {
    value.type_id()
}

pub fn through_as_ref(value: Box<dyn Any>) -> TypeId {
    value.as_ref().type_id()
}

pub fn the_box_itself() -> TypeId {
    TypeId::of::<Box<dyn Any>>()
}

pub fn plain(value: Box<i32>) -> TypeId {
    value.type_id()
}

pub fn unknown(value: Box<dyn Missing>) -> TypeId {
    value.type_id()
}
