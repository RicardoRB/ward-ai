pub fn fetch_data(n: i32) -> i32 {
    let my_value = n;
    my_value
}

const LIMIT: u32 = 1;

pub fn r#async(n: u32) -> bool {
    match n {
        LIMIT => true,
        _ => false,
    }
}

extern "C" {
    fn objc_msgSend();
    fn glClearColor(redValue: f32) -> isize;
}

unsafe extern "system" {
    pub fn getLastError() -> u32;
    pub safe fn setLastErrorEx(dwErrCode: u32);
}

extern "C" {
    fn printf(fmtStr: *const u8, ...) -> i32;
}
