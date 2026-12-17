package fixture

fun f() {
    registry.allowedOrigins("*")
    config.addAllowedOrigin("*")
    config.addAllowedOriginPattern("*")
    config.setAllowedOrigins(listOf("*"))
    response.setHeader("Access-Control-Allow-Origin", "*")
    response.addHeader("Access-Control-Allow-Origin", "*")
}
