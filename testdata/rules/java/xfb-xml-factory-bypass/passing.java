final class Check {
  Object make() {
    return javax.xml.parsers.DocumentBuilderFactory.newInstance();
  }
}

final class QuotedJavaXfbXmlFactoryBypass {
  // return new com.sun.org.apache.xerces.internal.jaxp.DocumentBuilderFactoryImpl();
  private String quoted = "return new com.sun.org.apache.xerces.internal.jaxp.DocumentBuilderFactoryImpl();";
}
