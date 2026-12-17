package fixture

fun f() {
    http.headers { it.frameOptions().disable() }
    headers.frameOptions().disable()
}
