use std::mem;

fn put(slot: &mut Option<u32>) -> Option<u32> {
    slot.replace(3)
}

fn take(slot: &mut Option<u32>) -> Option<u32> {
    mem::replace(slot, None)
}

fn swap_value(slot: &mut u32) -> u32 {
    mem::replace(slot, 3)
}

fn text() -> &'static str {
    "mem::replace(&mut slot, Some(3))"
}
// mem::replace(&mut slot, Some(3))
