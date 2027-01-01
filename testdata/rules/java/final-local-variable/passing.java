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
    for (final String z : xs) {
      use(z);
    }
    String w;
    w = "a";
    use(w);
    w = "b";
    use(w);
  }

  void use(String value) {}
}

final class Regrow {
  int[] grow(int count) {
    int[] buffer;
    do {
      buffer = new int[count];
      count = count * 2;
    } while (count < buffer.length);
    return buffer;
  }
}

final class CommentBeforeFinal {
  char first(String text) {
    // one letter is the usual case
    final char letter = text.charAt(0);
    return letter;
  }
}

final class Unnamed {
  void run(java.util.List<String> xs) throws Exception {
    int _ = xs.size();
    for (String _ : xs) {
      use("");
    }
    try (var _ = open()) {
      use("");
    }
  }

  AutoCloseable open() {
    return null;
  }

  void use(String value) {}
}
