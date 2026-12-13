package fixture

abstract class AbstractShape {
    abstract fun area(): Double
}

open class Shape

interface Drawable

sealed class Node

val note = "text with if (a) { } and 0xab and Suppress"
// a comment with if (a) { } and 0xab

actual abstract class FileSystem
