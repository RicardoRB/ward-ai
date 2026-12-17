package fixture

fun f() {
    val a = GCMParameterSpec(128, nonce)
    val b = GCMParameterSpec(128, nonce.copyOf())
    val c = GCMParameterSpec(tag, nonce)
    // GCMParameterSpec(128, ByteArray(12))
    val text = "GCMParameterSpec(128, ByteArray(12))"
}
