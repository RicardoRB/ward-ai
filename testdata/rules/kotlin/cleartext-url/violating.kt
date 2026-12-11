package fixture

fun f() {
    val a = URL("http://example.org/data")
    val b = URI.create("http://example.org/data")
    val c = HttpGet("http://example.org/data")
    val d = URL("ftp://files.example.org/a")
}
