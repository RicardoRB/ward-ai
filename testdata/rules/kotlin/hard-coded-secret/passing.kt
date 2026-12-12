package fixture

fun f(keyBytes: ByteArray, secret: String) {
    val a = SecretKeySpec(keyBytes, "AES")
    val b = SecretKeySpec(System.getenv("KEY").toByteArray(), "AES")
    val c = Algorithm.HMAC256(secret)
    val d = Keys.hmacShaKeyFor(keyBytes)
    // val x = Algorithm.HMAC256("signing-key")
    val text = "Algorithm.HMAC256(\"signing-key\")"
}
