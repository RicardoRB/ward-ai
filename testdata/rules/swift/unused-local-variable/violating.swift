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
