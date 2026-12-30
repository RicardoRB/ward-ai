let overlap = left.intersection(right).isEmpty
let shared = Set(names).intersection(others).isEmpty

func shapes(region: CGRect) {}
func members(region: Set<Int>, other: Set<Int>) -> Bool {
    region.intersection(other).isEmpty
}

func memberNamedBounds(b: Set<Int>, s: Shelf) {
    _ = s.bounds.intersection(b).isEmpty
}

struct Shelf { let bounds: Set<Int> = [] }
func declaredMember(b: Set<Int>, s: Shelf) {
    _ = s.bounds.intersection(b).isEmpty
}
