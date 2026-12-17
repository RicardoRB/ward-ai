package fixture

import javax.servlet.http.Cookie

fun f(cookie: Cookie) {
    cookie.domain = ".example.com"
    cookie.setDomain(".example.com")
    val a = ResponseCookie.from("a", "b").domain(".example.com").build()
    val b = Cookie(name = "n", domain = ".example.com")
}
