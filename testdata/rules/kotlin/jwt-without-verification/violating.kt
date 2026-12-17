package fixture

fun f() {
    val a = Jwts.parser().setSigningKey(key).parseClaimsJwt(token)
    val b = Jwts.parser().parsePlaintextJwt(token)
    val c = JWT.decode(token)
    val d = Algorithm.none()
}
