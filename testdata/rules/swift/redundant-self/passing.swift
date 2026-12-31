final class Counter {
  var count = 0
  var name = ""

  init(count: Int) {
    self.count = count
  }

  func rename(_ name: String) {
    self.name = name
  }

  func later() {
    queue.async {
      self.count += 1
    }
  }

  func shadowed() {
    let count = 3
    print(count + self.count)
  }

  func plain() -> Int {
    count + 1
  }
}

struct Limits {
    static let limit = 3
    func capped(_ value: Int) -> Bool {
        return value < Self.limit
    }
}
extension String? {
    func loud() -> String {
        guard let self else { return "" }
        return self.uppercased()
    }
}
struct Point {
    var x: Int
    init(x: Int) { self.x = x }
    func move(x: Int) { self.x = x }
    func later() {
        run { self.x = 1 }
        run { [weak self] in self?.x = 1 }
    }
    func read() {
        switch other {
        case let x: self.x = x
        }
    }
}

struct Rebound {
    var value = 0
    func inside(other: Rebound?) {
        if let self = other {
            print(self.value)
        }
    }
    func following(other: Rebound?) {
        guard let self = other else { return }
        print(self.value)
    }
}
