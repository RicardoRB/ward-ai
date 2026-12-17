fn state(shared: &Mutex<Shared>) {
    match shared.lock().unwrap().kind() {
        Kind::A => work(),
        Kind::B => rest(),
    }
}

fn cell(data: &RefCell<Shared>) {
    match data.borrow_mut().expect("held").value {
        1 => work(),
        _ => rest(),
    }
}
