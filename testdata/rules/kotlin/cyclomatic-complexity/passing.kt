package fixture

fun decide(x: Int): Int {
    if (x == 0) return 0
    if (x == 1) return 1
    if (x == 2) return 2
    if (x == 3) return 3
    if (x == 4) return 4
    if (x == 5) return 5
    if (x == 6) return 6
    if (x == 7) return 7
    if (x == 8) return 8
    return -1
}

fun pick(x: Int): Int =
    when (x) {
        0 -> 0
        1 -> 1
        2 -> 2
        3 -> 3
        4 -> 4
        5 -> 5
        6 -> 6
        7 -> 7
        8 -> 8
        else -> -1
    }
