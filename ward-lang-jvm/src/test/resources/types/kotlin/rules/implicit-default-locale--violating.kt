package fixture

fun shout(name: String): String = name.toUpperCase()
fun title(value: String): String = String.format("%s!", value)

class Holder(val name: String) {
    fun chained() = this.name.toUpperCase()
    fun call(list: List<String>) = list.first().toLowerCase()
    fun twice() = this.name.trim().toUpperCase().toLowerCase()
}
