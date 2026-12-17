fn pick(flag: bool, other: bool) {
    if flag {
        first();
        shared();
    } else {
        second();
        other_call();
    }
    if flag {
        let n = 1;
        log(n);
    } else {
        let n = 2;
        log(n);
    }
    if flag {
        shared();
    } else {
        shared();
    }
    if flag {
        first();
    } else if other {
        second();
    } else {
        third();
    }
}

// if flag { first(); shared(); } else { second(); shared(); } in a comment
const NOTE: &str = "if flag { first(); shared(); } else { second(); shared(); }";
