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

class Grown {
  void rows(java.util.List<String> names, StringBuilder out) {
    for (String n : names) {
      String line = "";
      for (String m : names) {
        line += "x";
      }
      out.append(line);
    }
  }
}

class Carried {
  String chain(java.util.List<String> xs) {
    String result = "";
    for (String x : xs) {
      String next = result + x;
      next += "-";
      result = next;
    }
    return result;
  }

  String buffered(java.util.List<String> xs, StringBuilder all) {
    for (String x : xs) {
      String seen = all.toString();
      seen += "-";
      all.append(seen);
    }
    return all.toString();
  }
}
