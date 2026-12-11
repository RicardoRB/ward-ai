func find(name: String, other: String) {
    let a = NSPredicate(format: "name == '\(name)'")
    let b = NSExpression(format: "\(other) + 1")
    let c = NSPredicate(format: "name == '\(name)'", argumentArray: nil)
}
