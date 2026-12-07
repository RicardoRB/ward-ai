class Sample {
  boolean same(String left, String right) {
    return left.equals(right);
  }

  boolean kind(Color a, Color b) {
    return a == b;
  }

  @Override
  public boolean equals(final Object other) {
    return this == other;
  }

  boolean console(java.io.InputStream in) {
    return in == System.in;
  }

  boolean ownerThread(Thread owner) {
    return Thread.currentThread() == owner;
  }

  boolean sameThread(Thread first, Thread second) {
    return first != second;
  }
}
