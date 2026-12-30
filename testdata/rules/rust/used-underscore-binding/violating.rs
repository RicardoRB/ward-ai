fn read(_input: u32) -> u32 {
    let _doubled = _input * 2;
    _doubled + 1
}

fn checked(map: &mut Map) {
    let _previous = map.insert();
    debug_assert!(_previous.is_none());
}

fn partly(_meta: Meta) {
    #[cfg(feature = "tracing")]
    record(_meta);
    keep(_meta);
}
