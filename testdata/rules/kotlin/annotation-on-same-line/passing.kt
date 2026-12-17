package fixture

@Foo class Single

class Holder {
    @Test @Slow fun both() {}

    @Inject lateinit var service: String
}

val text = "@Foo\nclass Single"
// @Foo
// class Single
