package fixture

fun f() {
    val a = Cipher.getInstance("AES/GCM/NoPadding")
    val b = Cipher.getInstance("AES/CBC/PKCS5Padding")
    val c = Cipher.getInstance(mode)
    // Cipher.getInstance("AES")
    val text = "Cipher.getInstance(\"AES\")"
}

// For RSA the middle part of the name selects no block mode.
fun oaep(): Cipher = Cipher.getInstance("RSA/ECB/OAEPWithSHA-256AndMGF1Padding")
