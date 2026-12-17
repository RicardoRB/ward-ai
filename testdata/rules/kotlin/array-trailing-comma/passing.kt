package fixture

val numbers = arrayOf(
    1,
    2,
)
val inline = arrayOf(1, 2)
val closed = arrayOf(1,
    2)
val empty = arrayOf()
val items = listOf(
    1,
    2
)

@Foo(values = [
    "x",
    "y",
])
class Tagged

val text = "arrayOf(\n    1\n)"
// val x = arrayOf(
//     1
// )
