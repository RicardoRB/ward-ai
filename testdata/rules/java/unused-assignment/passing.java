class Used {
  int compute() {
    return 1;
  }

  int used() {
    int x = compute();
    return x;
  }
}

class Finally {
  void run() {}

  void end(boolean failed) {}

  Finally begin() {
    boolean completed = false;
    try {
      run();
      completed = true;
      return this;
    } finally {
      end(!completed);
    }
  }
}

class NestedConditional {
  String pick(String a, String b) {
    return !a.isEmpty() ? null : b == null ? a : b;
  }

  String plain(String a, String b) {
    return a.isEmpty() ? null : b == null ? a : b;
  }

  String stored(String a, String b) {
    String result = !a.isEmpty() ? null : b == null ? a : b;
    return result;
  }

  String viaArgument(String arguments, String other) {
    return !"short".equals(arguments) ? null : other == null ? arguments : other;
  }

  String viaLogical(String preamble, String term) {
    return ";".equals(term) && preamble.isEmpty() ? '&' + preamble : "&amp;" + preamble;
  }
}
