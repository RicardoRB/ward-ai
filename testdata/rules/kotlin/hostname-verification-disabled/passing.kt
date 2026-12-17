package fixture

fun f() {
    val a = DefaultHostnameVerifier()
    val b = HostnameVerifier { host, session -> host == session.peerHost }
    val c = HostnameVerifier { _, _ -> false }
    // NoopHostnameVerifier.INSTANCE
    val text = "NoopHostnameVerifier.INSTANCE"
}
