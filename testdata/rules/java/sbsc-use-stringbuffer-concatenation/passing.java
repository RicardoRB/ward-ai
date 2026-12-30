class ConcatOk {
  String good(int n) {
    StringBuilder s = new StringBuilder();
    for (int i = 0; i < n; i++) {
      s.append("x");
    }
    return s.toString();
  }
}
class SumOk {
  long sum(java.util.List<Item> items, java.util.Map<String, Long> m) {
    long total = 0;
    for (Item i : items) {
      total += m.get("count");
    }
    int n = 0;
    while (n < 3) {
      n += "abc".length();
    }
    return total + n;
  }
}

final class QuotedJavaSbscUseStringbufferConcatenation {
  // s += "x";
  private String quoted = "s += \"x\";";
}

class Fresh {
  void lines(java.util.List<String> names, StringBuilder out) {
    for (String n : names) {
      String line = "name=";
      line += "x";
      out.append(line).append(n);
    }
  }
}
