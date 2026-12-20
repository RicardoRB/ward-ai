use super::super::common::lines as rule_lines;

fn flagged(source: &str) -> bool {
    !rule_lines("hex-format-width-without-zero-flag", source).is_empty()
}

fn all_flagged(sources: &[&str]) {
    for source in sources {
        assert!(flagged(source), "{source}");
    }
}

fn none_flagged(sources: &[&str]) {
    for source in sources {
        assert!(!flagged(source), "{source}");
    }
}

#[test]
fn a_percent_hex_width_without_a_zero_flag_after_an_escape_is_reported() {
    all_flagged(&[
        r#"x = "\\x%2x" % c"#,
        r#"x = "\\u%4X" % c"#,
        r#"x = "%%%2X" % c"#,
        r#"x = "\\x%-2x" % c"#,
        r#"x = "\\x%(a)2x" % d"#,
        r#"x = "\\x%*x" % (w, c)"#,
        r#"x = "\\x%2.3x" % c"#,
        r#"x = "\\x%2lx" % c"#,
        r#"x = "%s \\x%2x" % (a, b)"#,
        r#"x = "abc%d\\x%2x" % (a, b)"#,
        r#"x = "%2%\\x%2x" % c"#,
        r#"x = "%(a \\x%2x" % c"#,
        r#"x = "\\x" "%2x" % c"#,
    ]);
}

#[test]
fn a_percent_hex_that_is_padded_with_zeros_or_has_no_escape_before_it_is_fine() {
    none_flagged(&[
        r#"x = "\\x%02x" % c"#,
        r#"x = "\\x%x" % c"#,
        r#"x = "\\x%xx" % c"#,
        r#"x = "\\x%2d" % c"#,
        r#"x = "%2x" % c"#,
        r#"x = "%%2x" % c"#,
        r#"x = "a%2x" % c"#,
        r#"x = "\\x%s%2x" % (a, b)"#,
        r#"x = "%2\\x%2x" % c"#,
        r#"x = "\\x%2x".y"#,
        r#"x = b"\\x%2x" % c"#,
        "x = \"\\\\x%2x\"",
        r#"x = "\x41%2x" % c"#,
    ]);
}

#[test]
fn quotes_prefixes_and_implicit_concatenation_are_read_as_python_reads_them() {
    all_flagged(&[
        "x = '''\\\\x''' '%2x' % c",
        "x = \"\"\"\\\\x\"\"\" \"%2x\" % c",
        "x = r'\\x%2x' % c",
        "x = '\\\\x%2x' % c",
        "x = 'a\\'\\\\x%2x' % c",
        "x = '\\\n\\\\x' '%2x' % c",
    ]);
    none_flagged(&[
        "x = rb'\\x%2x' % c",
        "x = '\\x41' '%2x' % c",
    ]);
}

#[test]
fn only_percent_and_format_calls_use_the_string_as_a_format() {
    all_flagged(&[
        r#"x = "\\x{:2x}".format(c)"#,
    ]);
    none_flagged(&[
        r#"x = "\\x{:2x}".upper()"#,
        r#"x = "\\x%2x".upper() % c"#,
        r#"x = "\\x{:2x}".format"#,
        r#"x = "\\x{:2x}""#,
        r#"x = "\\x%2x" + c"#,
        r#"x = c % "\\x%2x""#,
        r#"x = f(a, "\\x{:2x}")"#,
    ]);
}

#[test]
fn a_format_field_with_a_space_padded_hex_width_after_an_escape_is_reported() {
    all_flagged(&[
        r#"x = "\\x{:2x}".format(c)"#,
        r#"x = "\\u{:4X}".format(c)"#,
        r#"x = "\\x{: >2x}".format(c)"#,
        r#"x = "\\x{:>2x}".format(c)"#,
        r#"x = "\\x{:<2x}".format(c)"#,
        r#"x = "\\x{:^2x}".format(c)"#,
        r#"x = "\\x{:=2x}".format(c)"#,
        r#"x = "\\x{:+2x}".format(c)"#,
        r#"x = "\\x{:z2x}".format(c)"#,
        r#"x = "\\x{:#2x}".format(c)"#,
        r#"x = "\\x{:2_x}".format(c)"#,
        r#"x = "\\x{:2,x}".format(c)"#,
        r#"x = "\\x{:2.3x}".format(c)"#,
        r#"x = "\\x{a[1:2]:>2x}".format(a=c)"#,
        r#"x = "\\x{a(1:2):>2x}".format(a=c)"#,
        r#"x = "\\x{:{w}x}".format(c, w=2)"#,
        r#"x = "\\x{:>{w}x}".format(c, w=2)"#,
        r#"x = "\\x{:{a}{b}x}".format(c, a=2, b=3)"#,
        r#"x = "ab{{\\x{:2x}".format(c)"#,
        r#"x = "abc{{\\x{:2x}".format(c)"#,
        r#"x = "abc}}\\x{:2x}".format(c)"#,
        r#"x = "}\\x{:2x}".format(c)"#,
        r#"x = "{}\\x{:2x}".format(a, c)"#,
        r#"x = "{:d}%{:2x}".format(a, c)"#,
        r#"x = f"\\x{c:2x}""#,
        r#"x = "\\x{:2x}{:2x}".format(a, b)"#,
    ]);
}

#[test]
fn a_format_field_that_pads_with_zeros_or_follows_no_escape_is_fine() {
    none_flagged(&[
        r#"x = "\\x{:02x}".format(c)"#,
        r#"x = "\\x{:0>2x}".format(c)"#,
        r#"x = "\\x{:x>2x}".format(c)"#,
        r#"x = "\\x{:x}".format(c)"#,
        r#"x = "\\x{:2d}".format(c)"#,
        r#"x = "\\x{:2xx}".format(c)"#,
        r#"x = "\\x{}".format(c)"#,
        r#"x = "{:2x}".format(c)"#,
        r#"x = "a{:2x}".format(c)"#,
        r#"x = "\\x{{:2x}}".format(c)"#,
        r#"x = "\\x{{}:2x}".format(c)"#,
        r#"x = "\\x}}{:2x}".format(c)"#,
        r#"x = "\\x{:{w}}".format(c, w=2)"#,
        r#"x = "\\x{:{w}x".format(c, w=2)"#,
        r#"x = "\\x{:2x".format(c)"#,
        r#"x = "\\x{a[1:2]:02x}".format(a=c)"#,
        r#"x = "\\x{a[1:2]}".format(a=c)"#,
        r#"x = "\\x{}{:2x}".format(a, c)"#,
    ]);
}
