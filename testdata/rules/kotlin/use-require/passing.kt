package fixture

fun check(count: Int) {
    require(count >= 0) { "negative" }
}
// if (count < 0) throw IllegalArgumentException("negative")
val ward1032_0 = "if (count < 0) throw IllegalArgumentException(\"negative\")"
