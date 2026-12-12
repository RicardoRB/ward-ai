fn pick(a: bool, b: bool) {
    if a { first(); } else if b { second(); }
    if a { first(); }
    if b { second(); }
    if a { first(); } else { other(); } if b { second(); }
}

// if a { first(); } if b { second(); } in a comment
const NOTE: &str = "if a { first(); } if b { second(); }";
