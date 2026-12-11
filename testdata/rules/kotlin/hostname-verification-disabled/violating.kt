package fixture

fun f() {
    val a = NoopHostnameVerifier.INSTANCE
    val b = NoopHostnameVerifier()
    val c = AllowAllHostnameVerifier()
    val d = HostnameVerifier { _, _ -> true }
}
