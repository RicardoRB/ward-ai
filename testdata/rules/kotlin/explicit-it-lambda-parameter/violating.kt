package fixture

fun next(values: List<Int>): List<Int> = values.map { it -> it + 1 }

fun indexed(list: List<Int>): List<Int> = list.mapIndexed { index, it -> index }
