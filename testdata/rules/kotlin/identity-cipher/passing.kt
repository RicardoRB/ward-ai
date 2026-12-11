package fixture

fun f() {
    val a = Cipher.getInstance("AES/GCM/NoPadding")
    val b = NullCipherFactory()
    // NullCipher()
    val text = "NullCipher()"
}
