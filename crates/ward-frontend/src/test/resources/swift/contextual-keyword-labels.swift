final class Owner {}

func bind(_ owner: Owner, setter: (Int) -> Void) {
    setter(1)
}

func access(get: Int, set: Int, willSet: Int, didSet: Int) -> Int {
    get + set + willSet + didSet
}

func start(owner: Owner) {
    bind(owner, setter: { [weak owner] value in
        print(owner as Any, value)
    })
    print(access(get: 1, set: 2, willSet: 3, didSet: 4))
}
