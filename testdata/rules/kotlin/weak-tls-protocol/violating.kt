package fixture

fun f() {
    val a = SSLContext.getInstance("SSL")
    val b = SSLContext.getInstance("TLSv1")
    val c = SSLContext.getInstance("TLSv1.1")
    val d = SSLContext.getInstance("SSLv3")
}
