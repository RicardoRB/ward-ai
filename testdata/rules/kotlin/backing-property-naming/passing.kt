package fixture

class Store {
    private val _items = mutableListOf<String>()
    val items: List<String> get() = _items
}

interface Effects

class Delegating(private val effects: Effects) : Effects by effects {
    private val _url = mutableListOf<String>()
    val url: List<String> = _url
}

class Anonymous : Effects by object : Effects {} {
    private val _other = mutableListOf<String>()
    val other: List<String> = _other
}

class Created : Effects by Defaults() {
    private val _third = mutableListOf<String>()
    val third: List<String> = _third
}
