class Counter {
  private int total;
  private static String label = "x";

  private void bump() {
    total++;
  }

  class Inner {
    void run() {
      total = total + 1;
      bump();
    }
  }

  Runnable task() {
    return new Runnable() {
      public void run() {
        System.out.println(label);
      }
    };
  }
}
