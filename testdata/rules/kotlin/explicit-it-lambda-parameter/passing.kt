package fixture

fun next(values: List<Int>): List<Int> = values.map { value -> value + 1 }

fun pair(values: List<Int>, others: List<Int>): List<Int> = values.zip(others) { it, other -> it }

fun plain(list: List<Int>): List<Int> = list.map { it }
// fun next(values: List<Int>): List<Int> = values.map { it -> it + 1 }
val ward1032_0 = "fun next(values: List<Int>): List<Int> = values.map { it -> it + 1 }"
