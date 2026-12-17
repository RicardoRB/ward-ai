package fixture

fun f() {
    mapper.activateDefaultTyping(validator)
    mapper.registerModule(module)
    mapper.disableDefaultTyping()
    // mapper.enableDefaultTyping()
    val text = "mapper.enableDefaultTyping()"
}
