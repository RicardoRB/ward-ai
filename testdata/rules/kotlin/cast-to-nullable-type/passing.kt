package fixture

fun f(a: Any) {
    val b = a as String
    val c = a as? String
    val d = a as? Int?
    // val e = a as String?
    val text = "a as String?"
}
