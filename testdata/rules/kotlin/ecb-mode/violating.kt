package fixture

fun f() {
    val a = Cipher.getInstance("AES/ECB/PKCS5Padding")
    val b = Cipher.getInstance("AES")
    val c = Cipher.getInstance("DES/ecb/NoPadding")
}

fun old(): Cipher = Cipher.getInstance("RSA/ECB/PKCS1Padding")

fun otherNames() {
    Cipher.getInstance("AES/ECB/OAEPPadding")
    Cipher.getInstance("rsa/ecb/pkcs1padding")
}
