package fixture

fun join(values: Array<String>): List<String> = values.toList()

fun inPlace(): List<String> = listOf(*arrayOf("a", "b")) + listOf(*emptyArray<String>())

fun numbers() = sum(*intArrayOf(1, 2))
