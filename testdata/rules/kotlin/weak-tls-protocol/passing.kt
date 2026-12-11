package fixture

fun f() {
    val a = SSLContext.getInstance("TLSv1.2")
    val b = SSLContext.getInstance("TLSv1.3")
    val c = SSLContext.getInstance("TLS")
    val d = SSLContext.getInstance(name)
    // SSLContext.getInstance("TLSv1")
    val text = "SSLContext.getInstance(\"TLSv1\")"
}
