import let Foundation.NSNotFound

enum Operation { case read(Int); case write(Int) }

extension Optional where Wrapped: ~Copyable {
    consuming func finish() -> Wrapped? { self }
}

final class Holder {
    nonisolated deinit {}
}

func check(_ value: Int?, _ result: Result<Int, Failure>?) {
    do throws(Failure) {
        try work()
    } catch {}
    switch result {
    case .success(let number)?:
        print(number)
    default:
        break
    }
    if case .some(let number)? = value { print(number) }
}

func operators(_ items: [Int]) -> [Int] {
    items.filter { $0 > 1 } + items.filter { $0 < 1 }
}

let seed = options.seed ?? .random(in: .min ... .max)

struct Holding {
    @Option(transform: {
        guard let value = Value(string: $0) else { throw Failure() }
        return value
    })
    var value: Value
}

let names = items.map(\.name)
let fallback = first ?? -1
