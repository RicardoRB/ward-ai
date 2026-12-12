class Holder {
  void run() {
    Object[] plain = new Object[3];
    String[] typed = new String[3];
    Object single = new String[3];
  }
}

final class QuotedArray {
  // Object[] names = new String[3];
  private String quoted = "Object[] names = new String[3];";
}
