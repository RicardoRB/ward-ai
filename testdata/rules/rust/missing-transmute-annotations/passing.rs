use std::mem::transmute;

fn convert(raw: u32) -> f32 {
    let typed: f32 = unsafe { transmute(raw) };
    let turbofish = unsafe { transmute::<u32, f32>(raw) };
    let note = "let x = transmute(raw);";
    // let x = transmute(raw);
    let _ = (typed, note);
    turbofish
}
