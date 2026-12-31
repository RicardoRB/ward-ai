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

const val QUERY = """
    select 1
"""

object Queries {
    private const val COUNT = "select " + """
        count(*)
    """
}

annotation class Sql(val value: String = """
    select 1
""")

@Sql("""
    select 2
""")
fun annotated() {}

@Sql(value = """
    select 3
""")
fun named() {}
