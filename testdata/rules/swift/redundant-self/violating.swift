struct Counter {
  var count = 0

  mutating func increment() {
    self.count += 1
  }

  func doubled() -> Int {
    return self.count * 2
  }
}
