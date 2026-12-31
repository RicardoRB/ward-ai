class Values {
  String a(int i) {
    String s = "a" + i;
    return s;
  }
}

final class QuotedJavaUselessStringValueOf {
  // String s = "a" + String.valueOf(i);
  private String quoted = "String s = \"a\" + String.valueOf(i);";
}

class Characters {
  private char[] held;

  String all(char[] chars, String word) {
    char[] local = new char[2];
    return "a" + String.valueOf(chars)
        + String.valueOf(held)
        + String.valueOf(this.held)
        + String.valueOf(local)
        + String.valueOf(word.toCharArray())
        + String.valueOf(new char[] {'a'})
        + String.valueOf(made())
        + String.valueOf(chars, 0, 1);
  }

  char[] made() {
    return held;
  }
}
