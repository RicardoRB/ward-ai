package fixture

fun f(cookie: Cookie) {
    val a = ResponseCookie.from("a", "b").secure(false).build()
    val b = Cookie(name = "n", value = "v", secure = false)
    cookie.secure = false
    sessionConfig.setUseSecureCookie(false)
}
