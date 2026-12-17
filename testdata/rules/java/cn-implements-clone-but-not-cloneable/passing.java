class Sample implements Cloneable {
  protected Object clone() throws CloneNotSupportedException {
    return super.clone();
  }
}

class Zone extends Base {
  protected Object clone() throws CloneNotSupportedException {
    return super.clone();
  }
  String wardText55 = "class A { Object clone() { return null; } }";
  // class A { Object clone() { return null; } }
}
