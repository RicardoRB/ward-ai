package demo;

final class Zeros {
  // -0 is the integer 0
  static final String TEXT = "-0";

  double real() {
    return -0.0;
  }

  int below() {
    return -1;
  }

  int none() {
    return 0 - 0;
  }
}
