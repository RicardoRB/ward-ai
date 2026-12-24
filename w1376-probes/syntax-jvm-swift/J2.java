class J2 {
  record Some(int number) {}
  static int read(Object value) {
    if (value instanceof Some(int number)) {
      return number;
    }
    return 0;
  }
}
