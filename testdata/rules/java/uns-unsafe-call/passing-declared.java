import jdk.internal.misc.*;

class Declared {
  Unsafe field = new Unsafe();

  static class Unsafe {
    int nothing;
  }
}
