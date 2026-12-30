final class Check {
  private int total;

  void keep(int value) {
    total = value;
  }

  void call(int value) {
    System.out.println(value);
  }

  void empty() {}

  int pure(int value) {
    int doubled = value * 2;
    return doubled;
  }
}

final class MayThrow {
  void load() {
    Object ignored = Other.VALUE;
  }

  void index(int[] values) {
    int first = values[0];
  }

  void divide(int divisor) {
    int quotient = 1 / divisor;
  }

  void shrink(int total, int parts) {
    total %= parts;
  }

  void narrow(Object value) {
    String text = (String) value;
  }

  void length(int[] values) {
    int size = values.length;
  }
}
