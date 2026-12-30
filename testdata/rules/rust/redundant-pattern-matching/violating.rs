pub fn has(o: Option<i32>) -> bool {
    if let Some(_) = o {
        return true;
    }
    false
}

pub fn read(file: &mut std::fs::File, buffer: &mut [u8]) {
    use std::io::Read;
    if let Ok(_) = file.read(buffer) {}
}

fn configured(conf: &Conf) -> bool {
    if let Some(_) = conf.read() {
        return true;
    }
    false
}
