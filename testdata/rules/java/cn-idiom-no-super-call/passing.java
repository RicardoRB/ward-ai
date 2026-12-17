class Sample {
  Object clone() throws CloneNotSupportedException {
    return super.clone();
  }
}

class Named {
  void test_clone() {
  }
  String wardText54 = "Object clone() { return super.clone(); }";
  // Object clone() { return null; }
}
