package fixture

fun f() {
    headers.frameOptions().sameOrigin()
    headers.frameOptions().deny()
    headers.contentTypeOptions().disable()
    // headers.frameOptions().disable()
    val text = "headers.frameOptions().disable()"
}
