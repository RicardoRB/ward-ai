package fixture

@Throws(java.io.IOException::class)
fun a() {}
@Throws(IllegalStateException::class)
fun b() {}
@Throws(Exception::class)
fun c() {}
// @Throws(RuntimeException::class)
val text = "@Throws(RuntimeException::class)"
