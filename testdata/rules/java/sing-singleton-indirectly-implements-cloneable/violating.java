class Registry extends Base {
  private static Registry instance = new Registry();

  private Registry() {
  }
}

class Base implements Cloneable {
}

class Copying extends Base {
  private static Copying instance = new Copying();

  private Copying() {
  }

  @Override
  public Object clone() throws CloneNotSupportedException {
    return super.clone();
  }
}
