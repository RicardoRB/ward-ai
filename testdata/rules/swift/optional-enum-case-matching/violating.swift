enum Mode { case fast, slow }

func run(_ mode: Mode?) {
    switch mode {
    case .fast?:
        break
    case .slow?, .none:
        break
    default:
        break
    }
}
