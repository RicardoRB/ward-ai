package fixture

fun f() {
    generator.initialize(1024)
    generator.initialize(512, random)
    val s = RSAKeyGenParameterSpec(1536, exponent)
}
