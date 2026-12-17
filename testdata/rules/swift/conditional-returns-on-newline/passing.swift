func check(_ value: Int?) -> Int {
    if value == nil {
        return 0
    }
    guard let value else {
        return -1
    }
    let pick = { return 2 }
    return value + pick()
}

// if value == nil { return 0 } in a comment
let note = "if value == nil { return 0 }"
