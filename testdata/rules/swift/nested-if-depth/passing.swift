func check(a: Bool, b: Bool, c: Bool) {
    if a {
        if b {
            print("two")
        }
    }
    if a {
        print("1")
    } else if b {
        print("2")
    } else if c {
        print("3")
    } else if a {
        print("4")
    }
    // if a { if b { if c { } } }
    let text = "if a { if b { if c { } } }"
}
