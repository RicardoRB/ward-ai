// passes
class Registry extends Base {
  private static Registry instance = new Registry();

  private Registry() {
  }
}

class Base {
}

final class Single extends Base2 {
  private static final Single INSTANCE = new Single();

  private Single() {
  }

  public static Single getInstance() {
    return INSTANCE;
  }

  @Override
  public Object clone() throws CloneNotSupportedException {
    throw new CloneNotSupportedException("one instance only");
  }
}

class Base2 implements Cloneable {
}
