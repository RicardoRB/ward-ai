class Sample {
  int run(final int input) {
    final int doubled = input * 2;
    for (final String name : java.util.List.of("a")) {
      doubled2(name);
    }
    try {
      doubled2("x");
    } catch (final RuntimeException failure) {
      return 0;
    }
    return doubled;
  }

  void doubled2(String name) {}
}
