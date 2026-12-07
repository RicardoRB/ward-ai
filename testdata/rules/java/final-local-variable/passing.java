class Passing {
  int run(int input) {
    int count = 0;
    count++;
    int value;
    if (input > 0) {
      value = input;
    } else {
      value = 0;
    }
    return count + value;
  }

  void each(java.util.List<String> xs) {
    for (String x : xs) {
      x = x.trim();
      use(x);
    }
    for (final String z : xs) {
      use(z);
    }
    String w;
    w = "a";
    w = "b";
    use(w);
  }

  void use(String value) {}
}
