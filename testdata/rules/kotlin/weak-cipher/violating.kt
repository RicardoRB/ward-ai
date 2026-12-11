package fixture

fun f() {
    val a = Cipher.getInstance("DES")
    val b = Cipher.getInstance("DESede/CBC/PKCS5Padding")
    val c = KeyGenerator.getInstance("RC4")
    val d = SecretKeyFactory.getInstance("Blowfish")
}
