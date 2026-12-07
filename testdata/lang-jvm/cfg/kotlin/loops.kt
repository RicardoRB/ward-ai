fun total(items: List<Int>): Int {
    var sum = 0
    outer@ for (item in items) {
        if (item < 0) continue
        for ((index, other) in items.withIndex()) {
            if (index > item) break@outer
            sum += other
        }
    }
    var count = 0
    do {
        count++
    } while (count < sum)
    while (true) {
        if (count > 100) break
        count *= 2
    }
    return count
}
