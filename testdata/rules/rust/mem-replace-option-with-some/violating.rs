use std::mem;

fn put(slot: &mut Option<u32>) -> Option<u32> {
    mem::replace(&mut slot_ref, Some(3))
}

fn put_std(slot: &mut Option<u32>) -> Option<u32> {
    std::mem::replace(&mut slot_ref, Some(4))
}
// stays high certainty: mem::replace is a path call
