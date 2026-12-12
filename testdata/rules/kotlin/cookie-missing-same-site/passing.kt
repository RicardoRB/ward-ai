package fixture

import org.springframework.http.ResponseCookie

fun f(serializer: DefaultCookieSerializer) {
    val a = ResponseCookie.from("a", "b").sameSite("Lax").build()
    val b = ResponseCookie.from("a", "b").httpOnly(true).sameSite("Strict").build()
    serializer.setSameSite("Lax")
    // val c = ResponseCookie.from("a", "b").build()
    val text = "ResponseCookie.from(a, b).build()"
}
