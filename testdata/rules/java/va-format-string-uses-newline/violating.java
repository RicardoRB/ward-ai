final class Sample {
  String line() {
    String text = String.format("a\n");
    return text;
  }
}

final class Mixed {
  String lines(int n) {
    String odd = String.format("a\\\n %d", n);
    return odd + String.format("\\n %d\n", n);
  }
}
