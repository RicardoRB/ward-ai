class Passing {
  int count;

  void run(int size) {
    for (int i = 0; i < size; i++) {
      count += i;
    }
    for (int x : new int[] {1}) {
      count += x;
    }
    try {
      count++;
    } catch (RuntimeException e) {
      count--;
    }
    java.util.function.IntUnaryOperator step = n -> n + 1;
    int total = size;
  }
}
