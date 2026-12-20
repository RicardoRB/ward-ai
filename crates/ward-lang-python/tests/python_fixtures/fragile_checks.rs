//! The strict fragile-code checks, run through their rules over inline source (moved from unit
//! tests, which may not reach the frontend from the domain layer).

use super::common::lines as rule_lines;

mod compare_digest {
    use super::rule_lines;

    fn lines(source: &str) -> Vec<usize> {
        rule_lines("compare-digest-argument-not-bytes", source)
    }

    #[test]
    fn a_call_through_hmac_or_secrets_with_an_unknown_argument_is_reported() {
        let source = "import hmac\nimport secrets\nhmac.compare_digest(a, b)\nsecrets.compare_digest(a, b'x')\nhmac.digest(a, b)\nother.compare_digest(a, b)\n";
        assert_eq!(lines(source), [3, 4]);
    }

    #[test]
    fn a_bare_call_counts_only_when_the_function_is_imported_from_hmac_or_secrets() {
        assert_eq!(lines("from hmac import compare_digest\ncompare_digest(a, b)\n"), [2]);
        assert_eq!(lines("from secrets import compare_digest\ncompare_digest(a, b)\n"), [2]);
        assert!(lines("compare_digest(a, b)\n").is_empty());
        assert!(lines("from other import compare_digest\ncompare_digest(a, b)\n").is_empty());
        assert!(lines("from hmac import new\ncompare_digest(a, b)\n").is_empty());
    }

    #[test]
    fn only_a_call_with_two_plain_positional_arguments_is_read() {
        assert!(lines("import hmac\nhmac.compare_digest(a)\n").is_empty());
        assert!(lines("import hmac\nhmac.compare_digest(a, b, c)\n").is_empty());
        assert!(lines("import hmac\nhmac.compare_digest(a, key=b)\n").is_empty());
        assert!(lines("import hmac\nhmac.compare_digest(*a)\n").is_empty());
        assert!(lines("import hmac\n[hmac].compare_digest(a, b)\n").is_empty());
    }

    #[test]
    fn bytes_literals_and_bytes_calls_are_known_bytes() {
        let known = [
            "b'x'",
            "B'x'",
            "rb'x'",
            "b'a' b'b'",
            "x.encode()",
            "x.digest()",
            "bytes(x)",
            "bytearray(x)",
            "b','.join(parts)",
            "b'x'.upper()",
        ];
        for argument in known {
            let source = format!("import hmac\nhmac.compare_digest({argument}, b'')\n");
            assert!(lines(&source).is_empty(), "{argument}");
        }
    }

    #[test]
    fn a_str_or_an_unknown_expression_is_not_known_bytes() {
        let unknown = [
            "'x'",
            "'a' 'b'",
            "b'a' 'b'",
            "[a]",
            "x.strip()",
            "x.encode[0]",
            "x.encode(errors='ignore')",
            "','.join(parts)",
            "s.join(parts)",
            "y.z.join(parts)",
            "str(x)",
            "x",
        ];
        for argument in unknown {
            let source = format!("import hmac\nhmac.compare_digest({argument}, b'')\n");
            assert_eq!(lines(&source), [2], "{argument}");
        }
    }

    #[test]
    fn a_parameter_is_bytes_only_when_it_is_annotated_so() {
        let source = "import hmac\ndef f(a: bytes, b: str, c, d: memoryview):\n    hmac.compare_digest(a, d)\n    hmac.compare_digest(a, b)\n    hmac.compare_digest(a, c)\n";
        assert_eq!(lines(source), [4, 5]);
    }

    #[test]
    fn a_name_is_bytes_when_the_function_only_assigns_bytes_to_it() {
        let source = "import hmac\ndef f(x):\n    a = b'x'\n    b = x.encode()\n    c = b'x'\n    c = x\n    hmac.compare_digest(a, b)\n    hmac.compare_digest(a, c)\n    hmac.compare_digest(a, never)\n";
        assert_eq!(lines(source), [8, 9]);
    }

    #[test]
    fn a_chain_of_assignments_is_followed_to_a_limited_depth() {
        let short = "import hmac\ndef f():\n    a = b\n    b = c\n    c = b'x'\n    hmac.compare_digest(a, b'')\n";
        assert!(lines(short).is_empty());
        let long = "import hmac\ndef f():\n    a = b\n    b = c\n    c = d\n    d = e\n    e = b'x'\n    hmac.compare_digest(a, b'')\n";
        assert_eq!(lines(long), [8]);
    }

    #[test]
    fn a_cycle_of_assignments_ends_with_an_unknown_argument() {
        let source = "import hmac\ndef f():\n    a = b\n    b = a\n    hmac.compare_digest(a, b'')\n";
        assert_eq!(lines(source), [5]);
    }
}

mod flag_parameter {
    use super::rule_lines;

    fn lines(source: &str) -> Vec<usize> {
        rule_lines("flag-parameter-only-selects-branch", source)
    }

    #[test]
    fn a_flag_that_only_tests_a_branch_and_is_passed_as_a_literal_is_reported() {
        assert_eq!(lines("def f(a, flag):\n    if flag:\n        return a\n    return 0\nf(1, True)\n"), [1]);
        assert_eq!(lines("def f(flag):\n    if flag:\n        return 1\n    return 0\nf(True)\n"), [1]);
        assert_eq!(lines("def f(flag):\n    if flag:\n        return 1\n    return 0\nf(flag=False)\n"), [1]);
    }

    #[test]
    fn the_literal_must_reach_the_parameter_by_its_position() {
        let def = "def f(a, b, flag):\n    if flag:\n        return a\n    return b\n";
        assert_eq!(lines(&format!("{def}f(1, 2, True)\n")), [1]);
        assert!(lines(&format!("{def}f(True, 2, 3)\n")).is_empty());
        assert!(lines(&format!("{def}f(1, True, 3)\n")).is_empty());
        assert!(lines(&format!("{def}f(1, 2, x)\n")).is_empty());
        assert!(lines(&format!("{def}f(1, 2)\n")).is_empty());
    }

    #[test]
    fn a_keyword_only_flag_is_passed_by_keyword_and_the_star_name_is_no_flag() {
        let star = "def f(\n    *args,\n    flag,\n):\n    if args:\n        pass\n    if flag:\n        pass\n";
        assert_eq!(lines(&format!("{star}f(args=True, flag=True)\n")), [3]);
        assert!(lines(&format!("{star}f(1, True)\n")).is_empty());
        let bare = "def f(\n    a,\n    *,\n    flag,\n):\n    if flag:\n        return a\n    return 0\n";
        assert_eq!(lines(&format!("{bare}f(1, flag=True)\n")), [4]);
        let double = "def f(\n    **options,\n    flag=False,\n):\n    if options:\n        pass\n    if flag:\n        pass\n";
        assert_eq!(lines(&format!("{double}f(options=True, flag=True)\n")), [3]);
    }

    #[test]
    fn the_default_and_the_annotation_of_the_flag_must_allow_a_boolean() {
        let body = "    if flag:\n        return 1\n    return 0\n";
        assert_eq!(lines(&format!("def f(flag=False):\n{body}f(True)\n")), [1]);
        assert_eq!(lines(&format!("def f(flag: bool = True):\n{body}f(True)\n")), [1]);
        assert_eq!(lines(&format!("def f(flag, other):\n{body}f(True, 1)\n")), [1]);
        assert!(lines(&format!("def f(flag=None):\n{body}f(True)\n")).is_empty());
        assert!(lines(&format!("def f(flag=3):\n{body}f(True)\n")).is_empty());
        assert!(lines(&format!("def f(flag: int):\n{body}f(True)\n")).is_empty());
    }

    #[test]
    fn a_name_that_is_an_attribute_or_a_call_keyword_is_no_use_of_the_parameter() {
        let call = |body: &str| format!("def f(flag):\n    if flag:\n        pass\n{body}f(True)\n");
        assert_eq!(lines(&call("    return o.flag\n")), [1]);
        assert!(lines(&call("    return g(x=flag)\n")).is_empty());
        assert!(lines(&call("    return flag.real\n")).is_empty());
        assert!(lines(&call("    return g(flag)\n")).is_empty());
    }

    #[test]
    fn every_use_must_be_the_whole_test_of_an_if_or_a_conditional() {
        let run = |body: &str| lines(&format!("def f(flag, x):\n{body}f(True, 1)\n"));
        assert_eq!(run("    if flag:\n        return 1\n    return 0\n"), [1]);
        assert_eq!(run("    if x:\n        return 1\n    elif flag:\n        return 2\n    return 0\n"), [1]);
        assert_eq!(run("    if not flag:\n        return 1\n    return 0\n"), [1]);
        assert_eq!(run("    return 1 if flag else 2\n"), [1]);
        assert!(run("    if flag and x:\n        return 1\n    return 0\n").is_empty());
        assert!(run("    if flag(x):\n        return 1\n    return 0\n").is_empty());
        assert!(run("    if x:\n        return flag\n    return 0\n").is_empty());
        assert!(run("    return flag if x else 2\n").is_empty());
        assert!(run("    return 1 if x else flag\n").is_empty());
        assert!(run("    if x: flag\n    return 0\n").is_empty());
        assert!(run("    return 0\n").is_empty());
    }

    #[test]
    fn a_method_is_called_through_an_attribute_that_binds_self() {
        let class = "class C:\n    def m(self, flag):\n        if flag:\n            return 1\n        return 0\n";
        assert_eq!(lines(&format!("{class}C().m(True)\n")), [2]);
        assert!(lines(&format!("{class}m(True)\n")).is_empty());
        assert!(lines(&format!("{class}C().m(self=True)\n")).is_empty());
        assert!(lines(&format!("{class}f(m)(True)\n")).is_empty());
    }

    #[test]
    fn a_call_that_is_not_a_plain_call_of_the_function_does_not_count() {
        let def = "def f(flag):\n    if flag:\n        return 1\n    return 0\n";
        assert!(lines(&format!("{def}f[True]\n")).is_empty());
        assert!(lines(&format!("{def}f(flag := True)\n")).is_empty());
        assert!(lines(&format!("{def}f(x)\n")).is_empty());
        assert!(lines(&format!("{def}g(True)\n")).is_empty());
    }

    #[test]
    fn a_decorator_other_than_staticmethod_or_classmethod_hides_how_the_function_is_called() {
        let method = |decorator: &str, signature: &str| {
            format!("class C:\n    {decorator}\n    def m({signature}):\n        if flag:\n            return 1\n        return 0\nC.m(True)\n")
        };
        assert_eq!(lines(&method("@staticmethod", "flag")), [3]);
        assert_eq!(lines(&method("@classmethod", "cls, flag")), [3]);
        assert!(lines(&method("@classmethod", "flag")).is_empty());
        assert!(lines(&method("@staticmethod", "self, flag")).is_empty());
        assert!(lines(&method("@cache", "flag")).is_empty());
        assert!(lines(&method("@property", "flag")).is_empty());
        let cached = "class C:\n    @cache\n    def m(self, flag):\n        if flag:\n            return 1\n        return 0\nC().m(True)\n";
        assert!(lines(cached).is_empty());
        let stacked = "class C:\n    @staticmethod\n    @cache\n    def m(flag):\n        if flag:\n            return 1\n        return 0\nC.m(True)\n";
        assert!(lines(stacked).is_empty());
        let in_class = |signature: &str, call: &str| {
            format!("class C:\n    @classmethod\n    def m({signature}):\n        if flag:\n            return 1\n        return 0\n{call}\n")
        };
        assert_eq!(lines(&in_class("cls, flag", "C.m(True)")), [3]);
        assert!(lines(&in_class("cls, flag", "C.m(cls=True)")).is_empty());
    }
}

mod hex_format_width {
    use super::rule_lines;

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
}
