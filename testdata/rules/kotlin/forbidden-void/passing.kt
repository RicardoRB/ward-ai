package fixture

fun run(): Unit = Unit
// fun run(): Void? = null
val ward1032_0 = "fun run(): Void? = null"

fun classes(name: TypeName) = when (name) {
    Void::class.asTypeName() -> 1
    else -> 2
}
