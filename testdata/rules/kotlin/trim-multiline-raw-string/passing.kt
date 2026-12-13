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
