class Sample {
  void run(int[] values, int n) {
    for (int i = 0; i < 10; i++) {
      final int doubled = i * 2;
      n += doubled;
    }
    for (final int v : values) {
      n += v;
    }
    for (int j = 0; j < n; j++) {
      int k = 0;
      k++;
    }
    // for (int i = 0; i < 3; i++) { i = 5; }
    final String text = "for (int i = 0; i < 3; i++) { i = 5; }";
  }
}
