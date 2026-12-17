func total(values: [Int]) -> Int {
    var sum = 0
    for value in values {
        let sum = value * 2
        print(sum)
    }
    if sum > 3 {
        var sum = 1
        sum += 1
    }
    return sum
}
