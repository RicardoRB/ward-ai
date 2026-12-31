class Passing {
  public static final int MAX = 1;
  private static int count;
  protected int size;
  private int a;

  Passing() {}

  void run() {}
}

class Depends {
  private static final int BASE = 1;
  public static final int LIMIT = BASE + 1;
  private int step;
  int stride = twice(step);

  private static int twice(int value) {
    return value * 2;
  }
}
