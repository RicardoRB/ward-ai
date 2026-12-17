fn pick(a: bool, b: bool) {
    if a {
        first();
    } else if b {
        second();
    } else
    {
        third();
    }
}

// } else
// if b { in a comment
const NOTE: &str = "} else\nif b {";
