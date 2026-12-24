func add(_ make: () throws -> Int) throws -> Int {
  var total = 0
  total += try make()
  return total
}
