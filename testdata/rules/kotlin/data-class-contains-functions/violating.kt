package fixture

data class Point(val x: Int, val y: Int) {
    fun distance(): Int = x + y
    fun scaled(factor: Int): Point {
        return Point(x * factor, y * factor)
    }
}
