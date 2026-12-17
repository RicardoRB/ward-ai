package fixture

fun f(text: String) {
    val r = text.trim().lowercase().replace("a", "b").take(3).drop(1)
    val s = text.trim().lowercase().replace("a", "b")
        .take(3).drop(1).reversed()
    val u = "text.trim().lowercase().replace().take().drop().reversed()"
    // text.trim().lowercase().replace().take().drop().reversed()
}
