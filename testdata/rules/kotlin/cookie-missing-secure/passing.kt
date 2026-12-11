package fixture

fun f(cookie: Cookie) {
    val a = ResponseCookie.from("a", "b").secure(true).build()
    val b = Cookie(name = "n", value = "v", secure = true)
    cookie.secure = true
    sessionConfig.setUseSecureCookie(true)
    val secure = false
    // cookie.secure = false
    val text = "cookie.secure = false"
}
