package fixture

@Foo @Bar class Pair1

@Named("x") class Parameterized

class Holder {
    @Test @Slow fun both() {}

    @Named("y") fun withArgument() {}

    @Inject @Named("z") lateinit var service: String
}
