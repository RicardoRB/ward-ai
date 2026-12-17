package fixture

fun f() {
    val a = GCMParameterSpec(128, nonce)
    val b = GCMParameterSpec(96, nonce)
    val c = GCMParameterSpec(bits, nonce)
    // GCMParameterSpec(32, nonce)
    val text = "GCMParameterSpec(32, nonce)"
}
