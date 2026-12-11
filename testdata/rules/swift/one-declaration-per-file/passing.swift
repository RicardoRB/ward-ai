struct Only {
    struct Nested {}
}

extension Only {
    struct Helper {}
}

func helper() {
    struct Local {}
}

// struct A {} struct B {} in a comment
let note = "struct A {} struct B {}"
