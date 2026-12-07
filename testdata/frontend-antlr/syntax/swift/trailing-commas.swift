func total(
    first: Int,
    second: Int,
) -> Int {
    first + second
}

func run(times: Int, _ body: (Int) -> Void) {
    body(times)
}

struct Pair<
    Left,
    Right,
> {
    var left: Left
    var right: Right
}

let sum = total(
    first: 1,
    second: 2,
)

let point = (
    x: 1,
    y: 2,
)

func start(owner: AnyObject) {
    run(
        times: 3,
    ) { value in
        print(value)
    }
    let action = { [weak owner,] in
        print(owner as Any)
    }
    action()
    let items = ["first": 1, "second": 2,]
    print(items, sum, point)
    let join = { (a: Int, b: Int,) in a + b }
    print(join(1, 2), words[0,], Table()[index: 1,])
}

struct Table {
    subscript(
        index: Int,
    ) -> Int {
        index
    }
}

let words = ["a", "b",]

enum Shape {
    case box(width: Int, height: Int,)
}

let (left, right,) = (1, 2)
let pair = Pair<Int, String,>(left: 1, right: "r")
let size: (Int, Int,) = (3, 4)
let add: (Int, Int,) -> Int = { $0 + $1 }
