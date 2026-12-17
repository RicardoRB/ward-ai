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
