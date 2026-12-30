class Base {
  // protected int hidden;
  static final String TEXT = "protected int hidden;";
  protected void run() {
    System.out.println("run");
  }
}

final class Leaf extends Base {
  @Override
  protected void run() {
    System.out.println("leaf");
  }
}

class Parent<T> {
  protected void accept(T value) {}

  protected <V> V convert(V value) {
    return value;
  }
}

class Middle extends Parent<String> {}

final class Last extends Middle {
  protected void accept(String value) {}

  protected <V> V convert(V value) {
    return value;
  }

  protected Object clone() throws CloneNotSupportedException {
    return super.clone();
  }

  protected void finalize() {}
}

final class Qualified extends Base {
  @java.lang.Override
  protected void run() {}
}
