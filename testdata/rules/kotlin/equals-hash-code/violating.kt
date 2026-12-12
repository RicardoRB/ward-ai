package fixture

class Left(val x: Int) {
    override fun equals(other: Any?): Boolean = other is Left
}

class Right(val x: Int) {
    override fun hashCode(): Int = x
}
