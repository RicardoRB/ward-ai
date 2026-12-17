package fixture

fun f() {
    PolicyStatement.Builder.create().actions(listOf("*")).resources(listOf("*")).build()
}
