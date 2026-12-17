package fixture

fun f() {
    val a = IvParameterSpec(randomBytes)
    val b = IvParameterSpec(iv.copyOf())
    val c = IvParameterSpec(ByteArray(size))
    val d = IvParameterSpec(name.toByteArray())
    // IvParameterSpec("abc".toByteArray())
    val text = "IvParameterSpec(\"abc\".toByteArray())"
}
