func check(_ x: Int) -> Int {
    if x > 1 {
        return 1
    }
    print("small")
    if x > 5 {
        print("five")
    } else {
        print("less")
    }
    if x > 6 {
        print("six")
    } else if x > 7 {
        return 7
    } else {
        print("rest")
    }
    // if x > 1 { return 1 } else { print("small") }
    let text = "if x > 1 { return 1 } else { print(1) }"
    return 0
}
