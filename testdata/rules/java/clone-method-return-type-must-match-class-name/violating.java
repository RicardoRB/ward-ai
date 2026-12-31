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

final class Outer {
  public Object clone() {
    return this;
  }

  static class Inner {
    protected Object clone() {
      throw new IllegalStateException();
    }
  }
}

final class Refusing {
  public Object clone() {
    throw new IllegalStateException();
  }

  static class Nested {
    public Object clone() {
      return this;
    }
  }
}
