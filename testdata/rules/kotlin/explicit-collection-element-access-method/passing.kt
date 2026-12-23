package fixture

fun f(items: List<String>, provider: Provider<String>) {
    val a = items[0]
    val b = items.get(0, 1)
    val c = items?.get(0)
    val d = provider.get()
    val e = items.get(index = 0)
    val text = "items.get(0)"
    // items.get(0)
    val f = listOf(1, 2)[0]
}

class Client {
    fun get(url: String): String = url
}

fun read(client: Client, field: java.lang.reflect.Field, target: Any, loaded: Loaded): Any? {
    val body = client.get("http://localhost")
    val made = Client().get(body)
    loaded.get(made)
    return field.get(target)
}
