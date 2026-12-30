class Registry {
  private static Registry instance = new Registry();

  private Registry() {
  }

  public Object clone() {
    return instance;
  }
}

class Lazy {
  private static Lazy instance;
  private static boolean open;

  private Lazy() {
  }

  @Override
  protected Object clone() throws CloneNotSupportedException {
    if (!open) {
      throw new CloneNotSupportedException();
    }
    return super.clone();
  }
}
