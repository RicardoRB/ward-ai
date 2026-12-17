package fixture

fun f() {
    val a = URL("https://example.org/data")
    val b = URL("http://localhost:8080/data")
    val c = URI.create("http://127.0.0.1/data")
    val d = URL(address)
    // URL("http://example.org/data")
    val text = "URL(\"http://example.org/data\")"
}
