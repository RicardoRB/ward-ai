package fixture

fun f(cookie: Cookie) {
    val a = ResponseCookie.from("a", "b").httpOnly(false).build()
    val b = Cookie(name = "n", value = "v", httpOnly = false)
    cookie.httpOnly = false
    sessionConfig.setUseHttpOnlyCookie(false)
    val repo = CookieCsrfTokenRepository.withHttpOnlyFalse()
}
