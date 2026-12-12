package fixture

class A(@param:Json b: Int, @param:Json val c: Int) {
    @property:Json val x = 1
    @field:Json val y = 2

    fun f() {
        @property:Json val z = 3
    }
}
