package fixture

@Foo
class Single

@Test
@Slow
fun both() {}

@Named("x")
class Parameterized

class Holder {
    @Inject lateinit var service: String

    @Deprecated
    fun old() {}
}

val text = "@Foo @Bar class Pair1"
// @Foo @Bar class Pair1

class Field {
    @JvmField @Rule
    val timeout = 5

    @Foo @Bar
    fun both() {}
}
