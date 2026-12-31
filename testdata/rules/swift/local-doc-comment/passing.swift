/// documents the function
func run() {
    // plain note
    let a = 1
    print(a)
}

/// documents the type
struct Box {
    /// documents the member
    var size = 0
}

let note = "/// not a comment"
func outer() {
    /// documents the nested function
    func inner() {}
    inner()
}
func blank() {
    let a = 1 /**/
    print(a)
}
