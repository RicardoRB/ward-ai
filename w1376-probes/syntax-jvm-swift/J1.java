class J1 {
  sealed interface Slot permits Some {}
  record Some(int number) implements Slot {}
  static int read(Object value) {
    if (value instanceof J1.Some(int number)) {
      return number;
    }
    return 0;
  }
}
