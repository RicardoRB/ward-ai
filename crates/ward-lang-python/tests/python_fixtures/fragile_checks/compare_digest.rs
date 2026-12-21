use super::super::common::lines as rule_lines;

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

#[test]
fn an_awaited_name_is_no_call_of_compare_digest() {
    assert!(lines("import hmac\nasync def f():\n    await hmac.compare_digest\n").is_empty());
    assert!(lines("from hmac import compare_digest\nasync def f():\n    await compare_digest\n").is_empty());
    assert!(lines("import hmac\nasync def f():\n    return await g(a, b)\n").is_empty());
    assert_eq!(lines("import hmac\nasync def f():\n    return hmac.compare_digest(await g(), b)\n"), [3]);
}
