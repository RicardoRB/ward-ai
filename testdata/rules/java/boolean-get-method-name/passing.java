class Passing {
  boolean isFoo() {
    return true;
  }
  boolean getFoo(int a) {
    return a > 0;
  }
  int getBar() {
    return 1;
  }
  String wardText41 = "boolean getReady() { return true; }";
  // boolean getReady() { return true; }
}

final class Supplying implements java.util.function.BooleanSupplier {
  @Override
  public boolean getAsBoolean() {
    return true;
  }
}
