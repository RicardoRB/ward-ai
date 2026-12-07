class Violating {
  int run(int a) {
    return run(a - 1);
  }
  void loop() {
    this.loop();
  }

  int twice(int n) {
    return twice(n);
  }

  int twice(long n) {
    return 2;
  }

  String same(String first, String second) {
    return same(first, second);
  }

  String same(String... parts) {
    return String.join(",", parts);
  }
}
