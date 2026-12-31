func compute() -> Int {
    let unused = 1
    return 2
}

func onlyInOneBranch() {
    #if DEBUG
    let flag = 1
    #endif
}

final class Loader {
    func load() {
        fetch { [weak self] in
            guard let `self` = self else { return }
            print(1)
        }
    }
}

func pattern() -> String {
    let digits = 6
    return #"\(digits) is plain text"#
}

func nested() -> String {
    let depth = 2
    return ##"\#(depth) is plain text"##
}
