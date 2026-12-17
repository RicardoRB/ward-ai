class Copy implements Cloneable {
  public Object clone() {
    return this;
  }
}

class Named {
  void test_clone() {
  }
  String wardText50 = "protected Object clone() { return null; }";
  // protected Object clone() { return null; }
}
