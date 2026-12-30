class Copy implements Cloneable {
  Object clone() {
    return this;
  }
}

class Open {
  protected Object clone() throws CloneNotSupportedException {
    throw new CloneNotSupportedException();
  }
}

final class Copied {
  public Object clone() {
    return this;
  }
}
