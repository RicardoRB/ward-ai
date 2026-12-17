package demo;

final class Counter {
  int count(String text) {
    int total = 0;
    for (char c : text.toCharArray()) {
      total += c;
    }
    return total;
  }
}
