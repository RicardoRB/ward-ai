package fixture

fun f(text: String) {
    val r = text.trim().lowercase().replace("a", "b").take(3).drop(1).reversed()
}
