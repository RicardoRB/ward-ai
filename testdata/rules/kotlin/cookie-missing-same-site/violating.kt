package fixture

import org.springframework.http.ResponseCookie

fun f(serializer: DefaultCookieSerializer) {
    val a = ResponseCookie.from("a", "b").httpOnly(true).build()
    val b = ResponseCookie.from("a", "b").build()
    serializer.setSameSite(null)
}
