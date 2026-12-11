package fixture

fun f() {
    factory.setFeature("http://xml.org/sax/features/external-general-entities", false)
    factory.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true)
    factory.setFeature(name, true)
    factory.setExpandEntityReferences(false)
    factory.setXIncludeAware(false)
    // factory.setXIncludeAware(true)
    val text = "factory.setXIncludeAware(true)"
}
