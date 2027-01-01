func prepare() throws {
    do {
        try load()
    } catch {
        print(error)
    }
}

func load() throws {}

// do { print(1) } in a comment
let note = "do { print(1) }"
func search(x: Int) {
    found: do {
        if x > 0 { break found }
        work()
    }
    after()
}
