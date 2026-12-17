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
