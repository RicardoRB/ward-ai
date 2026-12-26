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

interface Supplier

class DefaultSupplier : Supplier

class SlidesSupplier : Supplier by DefaultSupplier() {
    val slides = 1
}

object Shared : Supplier by DefaultSupplier() {
    val size = 1
}

fun anonymous(): Supplier = object : Supplier by DefaultSupplier() {
    val size = 1
}
