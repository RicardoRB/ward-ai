struct Slot {
    raw: u32,
}

impl Slot {
    fn get(&mut self) -> &mut u32 {
        &mut self.raw
    }

    fn view(&self) -> &u32 {
        &self.raw
    }

    fn refill<'a>(&self, target: &'a mut u32) -> &'a mut u32 {
        *target = self.raw;
        target
    }
}

fn exclusive(slot: &mut Slot) -> &mut u32 {
    &mut slot.raw
}

fn make(value: u32) -> &'static mut u32 {
    Box::leak(Box::new(value))
}

fn text() -> &'static str {
    // fn grab(cell: &Slot) -> &mut u32
    "fn grab(cell: &Slot) -> &mut u32"
}

struct Arena {
    cells: Vec<u32>,
}

impl Arena {
    fn leak(&self) -> &mut u32 {
        Box::leak(Box::new(self.cells.len() as u32))
    }
}
