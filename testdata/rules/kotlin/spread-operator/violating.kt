package fixture

fun join(values: Array<String>): List<String> = listOf(*values)

fun derived(): List<String> = listOf(*arrayOf("a").reversedArray())
fun built(): List<String> = listOf(*build())
