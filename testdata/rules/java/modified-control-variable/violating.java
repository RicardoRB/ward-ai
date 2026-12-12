class Sample {
  void run(int[] values) {
    for (int i = 0; i < 10; i++) {
      i += 2;
    }
    for (int v : values) {
      v = v + 1;
    }
    for (int j = 0; j < 3; j++) {
      --j;
    }
  }
}
