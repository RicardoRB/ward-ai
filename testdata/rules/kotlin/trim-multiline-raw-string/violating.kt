package fixture

val a = """
    first
    second
"""
fun f(): String {
    return """
        one
        two
    """
}
val bare = """
    |first
    |second
    """
val lines = """
    one
    two
    """.lines()

fun untrimmed(): String {
    val kept = """
        a
        """
    val other = "b"
    return other.trimIndent() + kept
}

val constant = """
    select 1
"""

@Deprecated("old")
val old = """
    select 2
"""

annotation class Holder {
    companion object {
        val text = """
            held
        """
    }
}
