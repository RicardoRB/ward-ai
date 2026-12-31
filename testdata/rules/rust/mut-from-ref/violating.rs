fn grab(cell: &Slot) -> &mut u32 {
    unsafe { &mut *cell.raw }
}

struct Slot {
    raw: *mut u32,
}

impl Slot {
    fn get(&self) -> &mut u32 {
        unsafe { &mut *self.raw }
    }

    fn pick<'a>(&'a self, other: &'a u8) -> &'a mut u32 {
        let _ = other;
        unsafe { &mut *self.raw }
    }
}

trait Source {
    fn take(&self) -> &mut u32;
}

unsafe fn raw(slot: &Slot) -> &mut u32 {
    &mut *slot.raw
}
