class Counter {
  int shared;
  private int total;
  private static final int LIMIT = 3;
  private final int other = 1;

  void bump() {}

  class Inner {
    private int total;

    void run(int other) {
      shared++;
      bump();
      total++;
      System.out.println(LIMIT + other);
    }

    void local() {
      int other = 2;
      System.out.println(other);
    }
  }

  class Child extends Base {
    void run() {
      System.out.println(this.total);
    }
  }

  void direct() {
    total++;
  }
}
