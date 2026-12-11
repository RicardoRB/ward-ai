class Sample {
  static final boolean DEBUG = false;

  void run(int x, boolean flag) {
    if (flag && true) { x++; }
    boolean a = x > 2;
    boolean b = DEBUG && x == 1;
    boolean c = 1 + 2 > x;
    // if (true && false) {}
    String t = "1 > 2";
  }
}
