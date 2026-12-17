package fixture

fun hasEvens(values: List<Int>): Boolean = values.any { it % 2 == 0 }
// fun hasEvens(values: List<Int>): Boolean = values.filter { it % 2 == 0 }.isNotEmpty()
val ward1032_0 = "fun hasEvens(values: List<Int>): Boolean = values.filter { it % 2 == 0 }.isNotEmpty()"
