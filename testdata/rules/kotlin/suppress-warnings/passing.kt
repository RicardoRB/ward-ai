package fixture

@Deprecated("use other")
fun helper() {}

@SuppressFixture
fun other() {}

val text = "@Suppress(unused)"

val note = "text with if (a) { } and 0xab and Suppress"
// a comment with if (a) { } and 0xab
