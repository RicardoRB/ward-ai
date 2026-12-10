class Violating {
  int run(int input) {
    int first = input;
    int second = 2;
    second = second + 1;
    final int third = 3;
    return first + second + third;
  }

  void each(java.util.List<String> xs) {
    for (String x : xs) {
      use(x);
    }
    String y;
    y = "a";
    use(y);
  }

  void use(String value) {}
}
