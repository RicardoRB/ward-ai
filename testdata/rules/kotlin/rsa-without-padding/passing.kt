package fixture

fun f() {
    val a = Cipher.getInstance("RSA/ECB/OAEPWithSHA-256AndMGF1Padding")
    val b = Cipher.getInstance("AES/GCM/NoPadding")
    // Cipher.getInstance("RSA/ECB/NoPadding")
    val text = "Cipher.getInstance(\"RSA/ECB/NoPadding\")"
}
