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
