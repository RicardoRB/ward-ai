fn read(input: u32, _unused: u32) -> u32 {
    let _ = input;
    let _local = input * 2;
    let note = "_input * 2";
    // _input * 2
    input + note.len() as u32
}

fn traced(_meta: Meta, _assigned: usize, _ptr: *const u8) {
    #[cfg(feature = "tracing")]
    let task = trace(_meta);
    #[cfg(feature = "tracing")]
    record(_assigned);
    #[cfg(miri)]
    {
        let addr = _ptr.addr();
        forget(addr);
    }
    Meta {
        #[cfg(feature = "latency")]
        latency: _meta,
        id: 0,
    };
}

fn hooked() {
    on_end(move |_data| {
        #[cfg(feature = "latency")]
        assert_eq!(_data.latency(), None);
    });
}

fn replaced(lock: &Lock) {
    let _old;
    if lock.stale() {
        _old = lock.replace();
    }
}
