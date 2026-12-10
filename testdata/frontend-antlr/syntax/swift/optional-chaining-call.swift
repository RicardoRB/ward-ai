final class Runner {
  var onFinish: (() -> Void)?
  var onValue: ((Int) throws -> Void)?
  var configure: ((Int) async throws -> Void)?
  var handler: ((Int) -> Int)!

  func run(value: Int) async throws {
    onFinish?()
    try onValue?(value)
    try await configure?(value)
    let doubled = handler!(value)
    let picked = value > 0 ? doubled : value
    print(picked)
  }
}
