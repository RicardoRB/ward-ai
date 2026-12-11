enum Mode { case fast, slow }

func run(_ mode: Mode?) {
    switch mode {
    case .fast:
        break
    case .some(.slow):
        break
    case .none:
        break
    }
    let maybe: Mode? = .fast
    _ = maybe?.hashValue
}

// case .fast?: in a comment
let note = "case .fast?:"
