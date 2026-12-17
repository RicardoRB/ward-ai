package fixture

fun f() {
    val a = SecretKeySpec("0123456789abcdef".toByteArray(), "AES")
    val b = Keys.hmacShaKeyFor("signing-key-signing-key-signing".toByteArray())
    val c = Algorithm.HMAC256("signing-key")
}
