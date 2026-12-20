pub const MAX_SIZE: u32 = 8;
pub static LABEL: &str = "ward";

const _: () = assert!(MAX_SIZE > 0);

extern "C" {
    static kCFRunLoopDefaultMode: *const u8;
    static mut environ: *const u8;
}

unsafe extern "C" {
    pub static kCFAllocatorDefault: *const u8;
}
