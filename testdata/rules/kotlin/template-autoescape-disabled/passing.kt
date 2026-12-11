package fixture

fun f(builder: PebbleEngine.Builder, engine: Engine, flag: Boolean) {
    val a = builder.autoEscaping(true).build()
    engine.setAutoEscaping(flag)
    builder.autoEscape(true)
    // builder.autoEscaping(false)
    val text = "builder.autoEscaping(false)"
}
