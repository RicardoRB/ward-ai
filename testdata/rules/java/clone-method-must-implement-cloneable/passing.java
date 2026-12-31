class Copy implements Cloneable {
  Copy clone() {
    return this;
  }
}

class Zone extends Base {
  Zone clone() {
    return this;
  }
}

class Named {
  void test_clone() {
  }
  String wardText51 = "class A { public Object clone() { return null; } }";
  // class A { public Object clone() { return null; } }
}

class Refusing {
  @Override
  public final Object clone() throws CloneNotSupportedException {
    throw new CloneNotSupportedException();
  }
}
