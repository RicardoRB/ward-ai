package fixture

interface Source<item> {
    fun next(): item
}
