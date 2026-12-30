class Violating {
  boolean run(boolean a, boolean b, boolean c, boolean d, boolean e) {
    return a && b && c && d && e;
  }
}

class Flags {
  void run(boolean a, boolean b, boolean c, boolean d, boolean e) {
    boolean all = a & b & c & d & e;
    accept(a | b | c | d | e);
  }
}
