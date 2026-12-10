final class Nested {
  void run(final boolean a, final boolean b) {
    if (a) {
      if (b) {
        return;
      }
    }
  }

  void chain(final int c) {
    if (c == 1) {
      one();
    } else if (c == 2) {
      two();
    } else if (c == 3) {
      three();
    } else if (c == 4) {
      four();
    }
  }
}
