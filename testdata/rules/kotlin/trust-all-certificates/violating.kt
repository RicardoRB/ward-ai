package fixture

fun f() {
    val a = TrustAllStrategy.INSTANCE
    val b = TrustSelfSignedStrategy()
    val c = InsecureTrustManagerFactory.INSTANCE
    val d = TrustAllStrategy()
}
