class Passing {
  boolean run(boolean a, boolean b, boolean c, boolean d) {
    return a && b && c || d;
  }
}

class Masks {
  static final int A = 1;
  static final int B = 2;

  int mask(int flags) {
    return flags & (A | B | 4 | 8 | 16);
  }

  void set(Object style) {
    apply(Style.BOLD | Style.ITALIC | Style.UNDERLINE | Style.STRIKE | Style.DIM);
    int bits = 'a' ^ 'b' ^ 'c' ^ 'd' ^ 'e';
  }
}
