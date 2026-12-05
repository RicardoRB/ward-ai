pub fn read(p: &i32) -> i32 {
    *p
}

#[cfg(test)]
mod tests {
    fn in_test_module(p: *const i32) -> i32 {
        unsafe { *p }
    }
}

#[test]
fn test_function() {
    let p = &1 as *const i32;
    let n = unsafe { *p };
}
