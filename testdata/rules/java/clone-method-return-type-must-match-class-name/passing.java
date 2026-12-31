class Copy implements Cloneable {
  Copy clone() {
    return this;
  }
  String wardText52 = "Object clone() { return null; }";
  // Object clone() { return null; }
}

class Refused {
  @Override
  public final Object clone() throws CloneNotSupportedException {
    throw new CloneNotSupportedException();
  }
}

final class Sealed {
  @Override
  protected Object clone() throws CloneNotSupportedException {
    throw new CloneNotSupportedException();
  }
}
