package fixture

val a = """
    first
    second
""".trimIndent()
val b = """
    |first
    |second
""".trimMargin()
val c = """one line"""
val d = "first\nsecond"
// val e = """
//     text
// """
val text = "x\ny"
val f = (
    """
        |first
        |second
    """
).trimMargin()
val g = """
    |first
    |second
    |""".toHeap()
fun h() = check(
    """
    |first
    |second
    """.toHeap(),
)

fun raw(): String {
    val input =
        """
            # Hello
        """
    return input.trimIndent()
}

val top = """
    |first
    """

fun margin() = top.trimMargin()
