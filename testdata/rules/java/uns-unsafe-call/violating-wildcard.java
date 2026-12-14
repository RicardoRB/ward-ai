import sun.misc.*;

class Wildcard {
  Unsafe field;

  Object make() {
    return Unsafe.getUnsafe();
  }
}
