use std::mem::transmute;

fn convert(raw: u32) -> f32 {
    let direct = unsafe { transmute(raw) };
    let via_path = unsafe { std::mem::transmute(raw) };
    let _ = via_path;
    let plain: u32 = 1;
    let _ = plain;
    direct
}
