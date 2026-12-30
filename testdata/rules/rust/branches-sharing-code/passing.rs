fn pick(flag: bool, other: bool) {
    if flag {
        first();
        shared();
    } else {
        second();
        other_call();
    }
    if flag {
        let n = 1;
        log(n);
    } else {
        let n = 2;
        log(n);
    }
    if flag {
        shared();
    } else {
        shared();
    }
    if flag {
        first();
    } else if other {
        second();
    } else {
        third();
    }
}

fn pattern_bound(a: Option<u32>, x: u32) {
    if let Some(x) = a {
        first();
        log(x);
    } else {
        second();
        log(x);
    }
    if flag(x)
        && let Some(y) = a
    {
        first();
        log(y);
    } else {
        second();
        log(y);
    }
}

fn captured_in_a_string(flag: bool) {
    if flag {
        let count = 1;
        log(format!("{count}"));
    } else {
        let count = 2;
        log(format!("{count}"));
    }
}

fn longer_chain(a: bool, b: bool) {
    if a {
        first();
    } else if b {
        second();
        close();
    } else {
        third();
        close();
    }
    if a {
        first();
        close();
    } else if b {
        second();
        close();
    }
}

fn call_in_condition(queue: &mut Queue, state: &State, ready: bool) {
    if queue.is_empty() {
        open();
        first();
    } else {
        open();
        second();
    }
    if ready {
        ready.reset();
        first();
    } else {
        ready.reset();
        second();
    }
    if state.ready {
        state.bump();
        first();
    } else {
        state.bump();
        second();
    }
}

impl Service {
    fn run(&mut self) {
        if self.ready {
            self.tick();
            first();
        } else {
            self.tick();
            second();
        }
    }
}

fn guarded(flag: bool, shared_map: &Mutex<Map>, cell: &RefCell<Map>) {
    if flag {
        let map = shared_map.lock().unwrap();
        first(&map);
        notify();
    } else {
        second();
        notify();
    }
    if flag {
        first();
        notify();
    } else {
        let _span = span();
        second();
        notify();
    }
    if flag {
        let mut view = cell.borrow_mut();
        first(&mut view);
        notify();
    } else {
        second();
        notify();
    }
    if let Some(entry) = shared_map.lock().unwrap().first_entry() {
        first(entry);
        notify();
    } else {
        second();
        notify();
    }
}

// if flag { first(); shared(); } else { second(); shared(); } in a comment
const NOTE: &str = "if flag { first(); shared(); } else { second(); shared(); }";
