use super::Batch;

#[test]
fn a_number_that_is_only_cast_to_a_type_that_holds_it_is_noted() {
    let mut b = Batch::new();
    b.cast("let n = 3u8; n as u64", true);
    b.cast("let n: u8 = 3; n as u64", true);
    b.cast("let n: u8 = 3; (n as u64) + (n as u64)", true);
    b.run();
}

#[test]
fn a_number_cast_to_two_types_or_used_otherwise_is_not_noted() {
    let mut b = Batch::new();
    b.cast("let n = 3u8; (n as u64) + (n as u32) as u64", false);
    b.cast("let n = 3u8; n as u64 + u64::from(n)", false);
    b.cast("let n = 3u8; let m = n; m as u64", false);
    b.cast("let n = 3u8; n as u64; println!(\"{n}\"); 0", false);
    b.run();
}

#[test]
fn a_number_that_is_not_cast_at_all_is_not_noted() {
    let mut b = Batch::new();
    b.cast("let n = 3u8; 0", false);
    b.run();
}

#[test]
fn a_number_cast_to_its_own_type_or_a_non_number_is_not_noted() {
    let mut b = Batch::new();
    b.cast("let n = 3u8; n as u8 as u128", false);
    b.cast("let n = 3u8; n as char as u128", false);
    b.run();
}

#[test]
fn a_number_with_no_written_type_is_not_noted() {
    let mut b = Batch::new();
    b.cast("let n = 3; n as u64", false);
    b.cast("let n: Wide = 3; n as u64", false);
    b.cast("let n = 3foo; n as u64", false);
    b.run();
}

/// `(declared type, value, cast target, whether the cast is needless)`.
type CastRow = (&'static str, &'static str, &'static str, bool);

fn cast_rows(b: &mut Batch, rows: &[CastRow]) {
    for (declared, value, target, expected) in rows {
        let statement = format!("let n: {declared} = {value}; n as {target} as u128");
        b.cast(&statement, *expected);
    }
}

#[test]
fn an_unsigned_number_is_cast_without_loss_to_a_wider_or_signed_type_that_holds_it() {
    let mut b = Batch::new();
    cast_rows(&mut b, &[
        ("u8", "255", "u16", true),
        ("u8", "255", "i16", true),
        ("u8", "255", "i8", false),
        ("u8", "127", "i8", true),
        ("u8", "128", "i8", false),
        ("u8", "0", "i8", true),
        ("u64", "255", "u8", true),
        ("u64", "256", "u8", false),
        ("u64", "65535", "u16", true),
        ("u64", "65536", "u16", false),
        ("u64", "4294967295", "u32", true),
        ("u64", "4294967296", "u32", false),
        ("u64", "9223372036854775807", "i64", true),
        ("u64", "9223372036854775808", "i64", false),
        ("u64", "5", "i128", true),
        ("u64", "5", "u128", true),
        ("u32", "5", "usize", true),
        ("u32", "65535", "usize", true),
        ("u32", "65536", "usize", false),
        ("u32", "32767", "isize", true),
        ("u32", "32768", "isize", false),
        ("u8", "7", "isize", true),
        ("u128", "5", "u64", true),
    ]);
    b.run();
}

#[test]
fn a_signed_number_is_cast_without_loss_only_when_it_is_in_the_range_of_the_target() {
    let mut b = Batch::new();
    cast_rows(&mut b, &[
        ("i32", "-1", "u32", false),
        ("i32", "-1", "i64", true),
        ("i64", "-128", "i8", true),
        ("i64", "-129", "i8", false),
        ("i64", "127", "i8", true),
        ("i64", "128", "i8", false),
        ("i64", "-32768", "i16", true),
        ("i64", "-32769", "i16", false),
        ("i64", "32767", "i16", true),
        ("i64", "32768", "i16", false),
        ("i64", "-2147483648", "i32", true),
        ("i64", "-2147483649", "i32", false),
        ("i64", "2147483647", "i32", true),
        ("i64", "2147483648", "i32", false),
        ("i128", "-9223372036854775808", "i64", true),
        ("i128", "-9223372036854775809", "i64", false),
        ("i128", "9223372036854775807", "i64", true),
        ("i128", "9223372036854775808", "i64", false),
        ("i8", "-5", "i128", true),
        ("i8", "5", "u128", true),
        ("i8", "-5", "u128", false),
        ("i8", "5", "u8", true),
        ("i64", "-32768", "isize", true),
        ("i64", "-32769", "isize", false),
        ("i64", "32767", "isize", true),
        ("i64", "32768", "isize", false),
    ]);
    b.run();
}

#[test]
fn a_number_is_cast_to_a_float_only_when_its_significand_holds_it() {
    let mut b = Batch::new();
    cast_rows(&mut b, &[
        ("u32", "16777216", "f32", true),
        ("u32", "16777217", "f32", false),
        ("i32", "-16777216", "f32", true),
        ("i32", "-16777217", "f32", false),
        ("u64", "9007199254740992", "f64", true),
        ("u64", "9007199254740993", "f64", false),
        ("i64", "-9007199254740992", "f64", true),
        ("i64", "-9007199254740993", "f64", false),
        ("u32", "16777217", "f64", true),
        ("u64", "16777216", "f64", true),
    ]);
    b.run();
}

#[test]
fn a_float_is_cast_between_float_types_only_when_both_read_the_literal_alike() {
    let mut b = Batch::new();
    cast_rows(&mut b, &[
        ("f32", "1.5", "f64", true),
        ("f64", "1.5", "f32", true),
        ("f32", "0.1", "f64", false),
        ("f64", "0.1", "f32", false),
        ("f32", "2.0", "f64", true),
        ("f32", "1_0.2_5", "f64", true),
        ("f32", "1e40", "f64", false),
        ("f64", "1e300", "f32", false),
        ("f32", "1.5", "u8", false),
        ("f32", "1.5", "i32", false),
        ("u8", "3", "f32", true),
    ]);
    b.run();
}

#[test]
fn a_float_with_a_suffix_is_cast_when_its_text_is_exact() {
    let mut b = Batch::new();
    b.cast("let n = 1.5f32; n as f64", true);
    b.cast("let n = 1.5_f32; n as f64", true);
    b.cast("let n = 1.5f64; n as f32", true);
    b.cast("let n = 0.1f32; n as f64", false);
    b.cast("let n = 1.5f16; n as f64", false);
    b.run();
}

#[test]
fn a_negated_constant_is_cast_by_its_negative_value() {
    let mut b = Batch::new();
    b.cast("let n = -5i8; n as i64", true);
    b.cast("let n = -5i8; n as u64", false);
    b.cast("let n = -128i16; n as i8", true);
    b.cast("let n = -129i16; n as i8", false);
    b.cast("let n = -1.5f32; n as f64", true);
    b.cast("let n = -0.1f32; n as f64", false);
    b.cast("let n = - -5i8; n as i64", true);
    b.cast("let n = !5u8; n as u64", false);
    b.cast("let n = (5u8); n as u64", true);
    b.cast("let n = ((5u8)); n as u64", true);
    b.cast("let n = -(5i8); n as i64", true);
    b.run();
}

#[test]
fn an_arithmetic_constant_is_cast_by_its_value() {
    let mut b = Batch::new();
    b.cast("let n = 100u32 + 100; n as u8", true);
    b.cast("let n = 200u32 + 100; n as u8", false);
    b.cast("let n = 300u32 - 100; n as u8", true);
    b.cast("let n = 20u32 * 20; n as u8", false);
    b.cast("let n = 10u32 * 10; n as u8", true);
    b.cast("let n = 1000u32 / 5; n as u8", true);
    b.cast("let n = 1000u32 / 2; n as u8", false);
    b.cast("let n = 1000u32 % 300; n as u8", true);
    b.cast("let n = 1000u32 % 700; n as u8", false);
    b.cast("let n = 2u8 + 3 * 4 - 1; n as u64", true);
    b.run();
}

#[test]
fn a_constant_that_cannot_be_worked_out_is_not_cast_needlessly() {
    let mut b = Batch::new();
    b.cast("let n = 1u32 << 2; n as u64", false);
    b.cast("let n = 6u32 | 1; n as u64", false);
    b.cast("let n = 6u32 & 3; n as u64", false);
    b.cast("let n = 6u32 ^ 3; n as u64", false);
    b.cast("let n = 1u32 / 0; n as u64", false);
    b.cast("let n = 1u32 % 0; n as u64", false);
    b.cast("let n = 2u8 + 3u16; n as u64", false);
    b.cast("let n = 2u8 + 3u8; n as u64", true);
    b.cast("let n = 2u8 + 3.5; n as u64", false);
    b.cast("let n = 1.5f32 + 2.5; n as f64", false);
    b.cast("let n = compute(); n as u64", false);
    b.cast("let n = 1u32 == 1; n as u64", false);
    b.cast("let n = 2u32 < 3; n as u64", false);
    b.cast("let n = true; n as u64", false);
    b.cast("let n = 'a'; n as u64", false);
    b.cast("let n = 340282366920938463463374607431768211455u128; n as u64", false);
    b.run();
}

#[test]
fn a_binding_shadowed_in_the_function_is_not_cast_needlessly() {
    let mut b = Batch::new();
    b.cast("let n = 3u8; let n = 4u8; n as u64", false);
    b.run();
}

#[test]
fn a_private_constant_that_is_only_cast_is_noted() {
    let mut b = Batch::new();
    b.item("const N: u8 = 3;\npub fn f() -> u64 { N as u64 }", "N", true);
    b.item("static N: u8 = 3;\npub fn f() -> u64 { N as u64 }", "N", true);
    b.run();
}

#[test]
fn a_constant_that_something_outside_the_function_can_read_is_not_noted() {
    let mut b = Batch::new();
    b.item("pub const N: u8 = 3;\npub fn f() -> u64 { N as u64 }", "N", false);
    b.item("pub static N: u8 = 3;\npub fn f() -> u64 { N as u64 }", "N", false);
    b.item("static mut N: u8 = 3;\npub fn f() -> u64 { unsafe { N as u64 } }", "N", false);
    b.run();
}

#[test]
fn a_constant_of_a_file_with_child_modules_is_not_noted() {
    let mut b = Batch::new();
    b.item("mod other;\nconst N: u8 = 3;\npub fn f() -> u64 { N as u64 }", "N", false);
    b.item("mod other { pub fn g() {} }\nconst N: u8 = 3;\npub fn f() -> u64 { N as u64 }", "N", true);
    b.run();
}

#[test]
fn a_constant_of_a_function_is_read_through_that_function() {
    let mut b = Batch::new();
    b.item("pub fn f() -> u64 { const N: u8 = 3; N as u64 }", "N", true);
    b.item("mod other;\npub fn f() -> u64 { const N: u8 = 3; N as u64 }", "N", true);
    b.item("pub fn f() -> u64 { const N: u8 = 3; N as u64 + u64::from(N) }", "N", false);
    b.run();
}

#[test]
fn a_constant_used_without_a_cast_is_not_noted() {
    let mut b = Batch::new();
    b.item("const N: u8 = 3;\npub fn f() -> u64 { N as u64 }\npub fn g() -> u8 { N }", "N", false);
    b.item("const N: u8 = 3;\npub fn f() -> u64 { N as u64 }\npub fn g() -> u32 { N as u32 }", "N", false);
    b.run();
}

#[test]
fn a_constant_cast_to_a_type_that_loses_it_is_not_noted() {
    let mut b = Batch::new();
    b.item("const N: u64 = 300;\npub fn f() -> u8 { N as u8 }", "N", false);
    b.item("const N: u64 = 200;\npub fn f() -> u8 { N as u8 }", "N", true);
    b.run();
}

#[test]
fn a_constant_of_a_float_is_cast_when_exact() {
    let mut b = Batch::new();
    b.item("const N: f32 = 1.5;\npub fn f() -> f64 { N as f64 }", "N", true);
    b.item("const N: f32 = 0.1;\npub fn f() -> f64 { N as f64 }", "N", false);
    b.run();
}
