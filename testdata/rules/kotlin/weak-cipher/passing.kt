package fixture

fun f() {
    val a = Cipher.getInstance("AES/GCM/NoPadding")
    val b = Cipher.getInstance(name)
    val c = KeyGenerator.getInstance("AES")
    val d = Mapper.getInstance("DES")
    // Cipher.getInstance("DES")
    val text = "Cipher.getInstance(\"DES\")"
}
