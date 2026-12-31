package fixture

class Store {
    private val _items = mutableListOf<String>()
    val items: List<String> get() = _items
    val _count = 0
}

private val _orphan = mutableListOf<String>()

class Bus {
    private val hidden = 1

    companion object {
        private val _events = mutableListOf<String>()
        private val _hidden = 2
    }
}

private val _cache = mutableListOf<String>()

class Elsewhere {
    val cache: List<String> = emptyList()
}
