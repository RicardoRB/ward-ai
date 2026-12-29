package fixture

class ReaderTest {
    @Test
    fun read_emptyInput() {}

    @org.junit.jupiter.api.Test fun read_oneLine() {}

    @ParameterizedTest(name = "{0}")
    @ValueSource(strings = ["a"])
    fun read_each(value: String) {}

    @RepeatedTest(3)
    fun read_again_and_again() {}

    @TestFactory
    fun read_factory() = listOf<Int>()

    @Test(timeout = 5)
    fun read_in_time() {}
}
