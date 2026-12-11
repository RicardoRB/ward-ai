package fixture

import javax.servlet.http.Cookie

fun f(cookie: Cookie) {
    cookie.domain = "www.example.com"
    cookie.setDomain("www.example.com")
    val a = ResponseCookie.from("a", "b").domain("www.example.com").build()
    val b = Cookie(name = "n", domain = "example.com")
    val domain = ".example.com"
    // cookie.domain = ".example.com"
    val text = "cookie.domain = \".example.com\""
}
