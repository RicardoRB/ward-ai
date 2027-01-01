package fixture

class Cache(private val ignoredName: String) {
    private val unusedLimit = 10
    private var unusedCount = 0
    private val used = 1

    fun size() = used
}

class Named {
    // unusedInComment is not read
    private val unusedInComment = 1
    private val unusedInEscape = 2
    private val unusedInText = 3

    val text = "\$unusedInEscape unusedInText $" + """unusedInText"""
}

data class Size(val width: Int) {
    private val unusedInBody = 1

    private class Inner(private val unusedInPlainClass: Int)
}

@Entity
class Ledger {
    companion object {
        private val total = 0
    }
}

@Deprecated("old")
class Old {
    private val id = 0
}

@Entity
class Piece {
    private val health = 1
}

@com.example.game.Entity
class Monster {
    private val speed = 2
}
