package fixture

fun f() {
    registry.allowedOrigins("https://app.example.org")
    config.addAllowedOrigin(origin)
    config.setAllowedOrigins(listOf("https://a.example.org"))
    response.setHeader("Access-Control-Allow-Origin", origin)
    response.setHeader("X-Other", "*")
    // registry.allowedOrigins("*")
    val text = "registry.allowedOrigins(\"*\")"
}
