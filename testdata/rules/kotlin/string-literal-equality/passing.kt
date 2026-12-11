package fixture

fun same(name: String, other: String) = name == "root" || "admin" != other || name === other

val note = "text with if (a) { } and 0xab and Suppress"
// a comment with if (a) { } and 0xab
