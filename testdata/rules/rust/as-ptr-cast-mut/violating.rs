fn writable(buffer: &[u8]) -> *mut u8 {
    buffer.as_ptr() as *mut u8
}

struct Owner {
    bytes: Vec<u8>,
}

fn others(owner: &Owner, unknown: &Elsewhere) {
    write(owner.bytes.as_ptr() as *mut u8);
    write(unknown.as_ptr() as *mut u8);
}
