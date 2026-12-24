#[test]
fn shows() {
    let expected = str![[r#"
error: oops
 --> file.rs:1:1
"#]];
    check(expected);
}
