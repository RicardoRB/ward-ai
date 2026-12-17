package demo;

final class Holder {
  // class record {} would be refused
  static final String TEXT = "class record";

  void record(int value) {}

  void with(int value) {}

  final class Records {}
}
