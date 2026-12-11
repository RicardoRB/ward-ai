package demo;

final class Counter {
  // for (char c : text.toCharArray()) copies the text
  static final String TEXT = "text.toCharArray()";

  int count(String text) {
    int total = 0;
    for (int i = 0; i < text.length(); i++) {
      total += text.charAt(i);
    }
    return total;
  }

  char[] copy(String text) {
    return text.toCharArray();
  }
}
