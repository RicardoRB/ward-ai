struct Score {
    var rewards: Int
}

func rewards(_ data: [(Score, String)]) -> [Int] {
    data.map(\.0.rewards)
}

func names(_ data: [(Score, String)]) -> [String] {
    data.map(\.1)
}

let nested = \(Int, (Int, Int)).1.0

func inner(_ data: [(Int, (Int, Int))]) -> [Int] {
    data.map(\.1.1)
}

func innerFirst(_ data: [(Int, (Int, Int))]) -> [Int] {
    data.map(\.0.1)
}

func plain(_ t: (Int, (Int, Int))) -> Int {
    t.1.0 + t.1.1
}

let ratio = 0.1
let version = 1.5e3
