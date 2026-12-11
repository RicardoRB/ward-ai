func check(_ value: Int?) -> Int {
    if value == nil { return 0 }
    guard let value else { return -1 }
    return value
}
