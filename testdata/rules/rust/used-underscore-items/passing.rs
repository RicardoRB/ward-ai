fn helper() -> u32 {
    1
}

fn _unused_helper() -> u32 {
    2
}

fn run() -> u32 {
    let note = "_helper() + Holder::_inner()";
    // _helper() + Holder::_inner()
    helper() + note.len() as u32
}

fn limits() -> i64 {
    unsafe { libc::sysconf(libc::_SC_HOST_NAME_MAX) }
}
