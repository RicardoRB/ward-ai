package fixture

fun f() {
    factory.setFeature("http://xml.org/sax/features/external-general-entities", true)
    factory.setFeature("http://xml.org/sax/features/external-parameter-entities", true)
    factory.setFeature("http://apache.org/xml/features/disallow-doctype-decl", false)
    factory.setFeature("http://javax.xml.XMLConstants/feature/secure-processing", false)
    factory.setExpandEntityReferences(true)
    factory.setXIncludeAware(true)
}
