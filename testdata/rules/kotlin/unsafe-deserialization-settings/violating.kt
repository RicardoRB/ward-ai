package fixture

fun f() {
    mapper.enableDefaultTyping()
    mapper.enableDefaultTyping(ObjectMapper.DefaultTyping.NON_FINAL)
    mapper.activateDefaultTyping(LaissezFaireSubTypeValidator.instance)
    mapper.activateDefaultTyping(LaissezFaireSubTypeValidator())
}
