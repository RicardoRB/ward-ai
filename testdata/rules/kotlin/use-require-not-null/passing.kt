package fixture

fun use(value: String?) {
    requireNotNull(value)
    println(value)
}
// require(value != null)
val ward1032_0 = "require(value != null)"
