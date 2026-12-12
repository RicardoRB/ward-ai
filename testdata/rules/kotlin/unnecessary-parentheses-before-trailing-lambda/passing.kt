package fixture

fun run(block: () -> Unit) = block()

fun use() {
    run { println("x") }
    listOf(1).forEach { println(it) }
}

open class Person

class Vet : Person() {
    val name = "vet"
}

object Registry : Person() {
    val size = 0
}

val anonymous = object : Person() {
    val size = 1
}

class Binding

infix fun Binding.with(value: () -> Int) = value()

fun singleton(block: () -> Int) = block

fun bind() = Binding()

fun wire() {
    bind() with singleton { 1 }
}
