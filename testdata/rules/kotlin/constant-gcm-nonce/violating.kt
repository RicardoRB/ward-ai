package fixture

fun f() {
    val a = GCMParameterSpec(128, "twelvebytes!".toByteArray())
    val b = GCMParameterSpec(128, byteArrayOf(1, 2, 3))
    val c = GCMParameterSpec(128, ByteArray(12))
}
