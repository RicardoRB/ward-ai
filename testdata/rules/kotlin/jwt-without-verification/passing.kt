package fixture

fun f() {
    val a = Jwts.parser().setSigningKey(key).parseClaimsJws(token)
    val b = JWT.require(algorithm).build().verify(token)
    val c = Algorithm.HMAC256(secret)
    // JWT.decode(token)
    val text = "JWT.decode(token)"
}
