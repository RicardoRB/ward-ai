abstract class Params {
  int run(final int a, int b) {
    b += a;
    return b;
  }

  abstract void later(int c);

  void unused(int d) {}

  void lambda() {
    java.util.function.IntUnaryOperator op = value -> value;
  }
}
