class Counter {
  private int total;
  private int limit;

  int count() { return total; }
  int size() { return limit; }
}

class Other {
  int count() { return 1; }
}

class Quoted {
  // private int count;
  private String label = "int count() { return 1; }";
  int total() { return 1; }
}
