class Passing {
  private int count;
  private static int total;

  Passing(int count) {
    this.count = count;
  }

  void other(int amount) {
    count = amount;
  }

  static void add(int count) {
    count = count + 1;
  }

  void total(int total) {
    total = total + 1;
  }

  void inner() {
    Object o = new Object() {
      int count;
      void set(int count) {
        this.count = count;
      }
    };
  }
}
