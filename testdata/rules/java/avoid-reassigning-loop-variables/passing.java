final class Loops {
  void run(int[] values) {
    for (int i = 0; i < values.length; i++) {
      final int doubled = values[i] * 2;
    }
    for (final int value : values) {
      final int next = value + 1;
    }
  }
}
