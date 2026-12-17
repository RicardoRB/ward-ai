package fixture

class A(@Json b: Int, @Json val c: Int, @property:Json val d: Int) {
    @Json val x = 1
    @field:Json val y = 2
    @get:Json val w = 4
    // @property:Json val z = 3
    val text = "@property:Json val z = 3"
}
