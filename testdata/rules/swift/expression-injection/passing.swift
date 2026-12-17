func find(name: String) {
    let a = NSPredicate(format: "name == %@", name)
    let b = NSPredicate(format: "name == 'fixed'")
    // let c = NSPredicate(format: "name == '\(name)'")
    let note = "NSPredicate(format: \"name == '\\(name)'\")"
}
