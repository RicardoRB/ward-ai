fn work(guard: std::sync::Mutex<u32>) {
    let _guard = guard.lock();
    let _ = 5;
    let used = 5;
    let _call = used + 1;
    let note = "let _unused = 5;";
    // let _unused = 5;
    let _ = (used, note);
}
