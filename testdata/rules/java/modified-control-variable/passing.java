class Sample {
  void run(int[] values, int n) {
    for (int i = 0; i < 10; i++) {
      int doubled = i * 2;
      n += doubled;
    }
    for (int v : values) {
      n += v;
    }
    for (int j = 0; j < n; j++) {
      int k = 0;
      k++;
    }
    // for (int i = 0; i < 3; i++) { i = 5; }
    String text = "for (int i = 0; i < 3; i++) { i = 5; }";
  }
}
