class Violating {
  private int a;
  public int b;
  static int c;
  Violating() {}
  void m() {}
  int d;
}

class Independent {
  private static final int BASE = 1;
  public static final int LIMIT = 2;
  private int step;
  int stride = step(BASE);
}

class Shadowed {
  private int value;
  java.util.function.IntUnaryOperator same = value -> value;
}
