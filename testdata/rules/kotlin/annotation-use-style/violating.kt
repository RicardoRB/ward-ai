package fixture

@Tag(value = "a")
class A

@Named(value = "b")
fun f() {}

annotation class Single(val value: Int, val name: String = "")

annotation class Wide(val name: String = "", val value: Int = 0)

@Single(value = 1)
fun single() {}

class Schema {
    annotation class Shared(val name: String = "", val value: Int = 0)
}

@Shared(value = 3)
fun elsewhere() {}
