package fixture

fun f() {
    val a = Cipher.getInstance("AES/GCM/NoPadding")
    val b = Cipher.getInstance("AES/CBC/NoPadding")
    val c = Cipher.getInstance(mode)
    // Cipher.getInstance("AES/CBC/PKCS5Padding")
    val text = "Cipher.getInstance(\"AES/CBC/PKCS5Padding\")"
}
