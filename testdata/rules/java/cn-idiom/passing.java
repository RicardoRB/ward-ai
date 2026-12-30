class Sample implements Cloneable {
  public Object clone() throws CloneNotSupportedException {
    return super.clone();
  }
  String wardText53 = "class A implements Cloneable {}";
  // class A implements Cloneable {}
}
class Covariant implements Cloneable {
  @Override
  public Covariant clone() {
    try {
      return (Covariant) super.clone();
    } catch (CloneNotSupportedException e) {
      throw new IllegalStateException(e);
    }
  }
}
class Outer implements Cloneable {
  static class Inner implements Cloneable {
    public Inner clone() throws CloneNotSupportedException {
      return (Inner) super.clone();
    }
  }
  public Outer clone() throws CloneNotSupportedException {
    return (Outer) super.clone();
  }
}

class Duplicating implements Cloneable {
  Duplicating duplicate() throws CloneNotSupportedException {
    return (Duplicating) super.clone();
  }
}
