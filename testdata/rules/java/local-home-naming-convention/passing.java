interface PassingLocalHome extends EJBLocalHome {
}

final class QuotedJavaLocalHomeNamingConvention {
  // interface Violating extends EJBLocalHome {
  private String quoted = "interface Violating extends EJBLocalHome {";
}
