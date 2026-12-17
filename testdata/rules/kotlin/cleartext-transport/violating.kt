package fixture

fun f(builder: HttpUrl.Builder) {
    val spec = ConnectionSpec.CLEARTEXT
    val a = builder.scheme("http")
    val b = builder.scheme("ws")
}
