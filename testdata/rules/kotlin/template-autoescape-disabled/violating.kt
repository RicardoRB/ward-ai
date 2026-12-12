package fixture

fun f(builder: PebbleEngine.Builder, engine: Engine) {
    val a = builder.autoEscaping(false).build()
    engine.setAutoEscaping(false)
    builder.autoEscape(false)
}
