package fixture

@Tag("a")
class A

@Named(name = "b")
fun f() {}

@Retention(value = "x", level = 1)
class B

@Marker
class C

// @Tag(value = "a")
val text = "@Tag(value = \"a\")"

annotation class Column(val name: String = "", val value: Int = 0)

@Column(value = 1)
fun column() {}
