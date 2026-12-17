func total(values: [Int], sum: Int) -> Int {
    var count = 0
    if let count = Optional(count) {
        print(count)
    }
    for first in values { let item = first; print(item) }
    for second in values { let item = second; print(item) }
    return count
}

struct Holder {
    let sum = 1
    func run() {
        let sum = 2
        print(sum)
    }
}

// let count = 1 inside { let count = 2 }
let text = "var count = 1; if true { var count = 2 }"
func nested() {
    let task = Task {
        let task = 1
        print(task)
    }
    let value = { () -> Int in
        let work = 1
        return work
    }()
    let work = 2
    let _ = 3
    print(task, value, work)
}
func pick(step: Int, keys: [Int]) {
    switch step {
    case 0:
        let data = 1
        print(data)
    default:
        break
    }
    for key in keys {
        let data = key
        print(data)
    }
}
