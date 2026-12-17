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

func read(_ result: Result<Int, Failure>?) {
    switch result {
    case .success(let number)?:
        print(number)
    default:
        break
    }
}
