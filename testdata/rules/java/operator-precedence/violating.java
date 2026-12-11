class Sample {
  boolean run(boolean a, boolean b, boolean c, int x, int y) {
    boolean first = a || b && c;
    return first && x == 1 || y == 2 && c;
  }
}
