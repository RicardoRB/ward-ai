package fixture

fun f() {
    val a = IvParameterSpec("0123456789abcdef".toByteArray())
    val b = IvParameterSpec(byteArrayOf(0, 0, 0, 0))
    val c = IvParameterSpec(ByteArray(16))
    val d = IvParameterSpec("fixed".encodeToByteArray(), 0, 5)
}
