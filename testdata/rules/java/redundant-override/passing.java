class Child extends Base {
  @Override
  void run(int count, String name) {
    super.run(name, count);
  }

  @Override
  int total() {
    return super.total() + 1;
  }

  @Override
  public Object clone() throws CloneNotSupportedException {
    return super.clone();
  }

  @Override
  @Deprecated
  void old() {
    super.old();
  }

  @Override
  synchronized void locked() {
    super.locked();
  }

  void helper() {
    super.helper();
  }

  @Override
  void two() {
    log();
    super.two();
  }

  // @Override void run() { super.run(); }
  String text = "void run() { super.run(); }";
}

class Widening extends Style {
  // a public override can widen a protected method, so it is not redundant
  @Override
  public String separator() {
    return super.separator();
  }
}
