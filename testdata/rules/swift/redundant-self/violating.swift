struct Counter {
  var count = 0

  mutating func increment() {
    self.count += 1
  }

  func doubled() -> Int {
    return self.count * 2
  }
}
struct Counter {
    func bump() {
        self.count = 1
    }
    func hold() {
        run { guard let self else { return } }
        self.total = 1
    }
}

struct Holder {
    var value = 0
    func after(other: Holder?) {
        if let self = other {
            print(self.value)
        }
        print(self.value)
    }
    func before(other: Holder?) {
        print(self.value)
        guard let self = other else { return }
        print(self.value)
    }
}
