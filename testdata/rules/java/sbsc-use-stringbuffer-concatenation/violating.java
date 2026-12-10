class Concat {
  String bad(int n) {
    String s = "";
    for (int i = 0; i < n; i++) {
      s += "x";
    }
    return s;
  }
}
class ConcatMixed {
  String bad(java.util.List<String> xs) {
    long total = 0;
    String s = "";
    for (String x : xs) {
      s += x + "-";
    }
    return s + total;
  }
}
