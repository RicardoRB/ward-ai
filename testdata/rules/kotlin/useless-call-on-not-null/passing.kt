package fixture

fun names(values: List<String>?): List<String> = values.orEmpty()

fun empty(text: String?): Boolean = text.isNullOrEmpty()

fun all(first: Int?): List<Int?> = listOfNotNull(first, 2)
// fun names(): List<String> = listOf("a").orEmpty()
val ward1032_0 = "fun names(): List<String> = listOf(\"a\").orEmpty()"
