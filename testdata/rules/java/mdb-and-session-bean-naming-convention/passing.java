class PassingBean implements SessionBean {
}
class Other implements Runnable {
}

final class QuotedJavaMdbAndSessionBeanNamingConvention {
  // class Violating implements SessionBean {
  private String quoted = "class Violating implements SessionBean {";
}
