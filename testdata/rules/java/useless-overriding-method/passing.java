class Base {
  void run(int count) {
    System.out.println(count);
  }
}

final class Child extends Base {
  @Override
  void run(int count) {
    System.out.println(count + 1);
    super.run(count);
  }
}

final class QuotedJavaUselessOverridingMethod {
  // void run(int count) {
  private String quoted = "void run(int count) {";
}

class WidensVisibility extends Style {
  // a public override can widen a protected method, so it is not useless
  public String separator() {
    return super.separator();
  }
}
