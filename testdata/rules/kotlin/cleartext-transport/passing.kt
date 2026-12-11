package fixture

fun f(builder: HttpUrl.Builder, scheme: String) {
    val spec = ConnectionSpec.MODERN_TLS
    val a = builder.scheme("https")
    val b = builder.scheme(scheme)
    val c = builder.scheme("httpx")
    // val x = ConnectionSpec.CLEARTEXT
    val text = "ConnectionSpec.CLEARTEXT builder.scheme(\"http\")"
}
