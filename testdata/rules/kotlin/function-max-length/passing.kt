package fixture

fun computeTotal() {}

fun exactlyThirtyCharactersLongOne() {}

class Box : Printer {
    override fun renderTheCompleteListOfAllAvailableItems(): Int = 0

    fun `renders the complete list of all available items`() {}

    // fun computeTheTotalAmountOfAllTheOrders() {}
    val text = "fun computeTheTotalAmountOfAllTheOrders() {}"
}
