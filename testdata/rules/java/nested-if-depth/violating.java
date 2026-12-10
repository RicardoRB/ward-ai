final class Nested {
  void run(final boolean a, final boolean b, final boolean c) {
    if (a) {
      if (b) {
        if (c) {
          return;
        }
      }
    }
  }

  void chainWithInner(final boolean a, final boolean b, final boolean c) {
    if (a) {
      one();
    } else if (b) {
      if (c) {
        if (a) {
          return;
        }
      }
    }
  }
}
