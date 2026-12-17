package fixture

@Throws(RuntimeException::class)
fun a() {}
@Throws(Error::class, java.io.IOException::class)
fun b() {}
@Throws(Throwable::class)
fun c() {}
