class Passing {
  void run(int input) {
    int first = input;
    System.out.println(first);
  }
}

class Timed {
  void work() {}

  long measure() {
    long start = System.currentTimeMillis();
    long nanos = System.nanoTime();
    java.time.Instant begun = java.time.Instant.now();
    work();
    work();
    work();
    work();
    return System.currentTimeMillis() - start + System.nanoTime() - nanos + begun.getNano();
  }
}
