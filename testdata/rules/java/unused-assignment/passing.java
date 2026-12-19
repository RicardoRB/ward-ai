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

class BranchAssigned {
  String a() {
    return "a";
  }

  String b() {
    return "b";
  }

  int viaSwitch(boolean cond) {
    final String value;
    if (cond) {
      value = a();
    } else {
      value = b();
    }
    switch (value) {
      case "a":
        return 1;
      default:
        return 2;
    }
  }

  int viaSwitchExpression(boolean cond) {
    final String value;
    if (cond) {
      value = a();
    } else {
      value = b();
    }
    return switch (value) {
      case "a" -> 1;
      default -> 2;
    };
  }

  String viaRead(boolean cond) {
    final String value;
    if (cond) {
      value = a();
    } else {
      value = b();
    }
    return value;
  }

  String nested(boolean first, boolean second) {
    final String value;
    if (first) {
      if (second) {
        value = a();
      } else {
        value = b();
      }
    } else {
      value = "c";
    }
    return value;
  }

  String viaElseIf(int mode) {
    final String value;
    if (mode == 0) {
      value = a();
    } else if (mode == 1) {
      value = b();
    } else {
      value = "c";
    }
    return value.trim();
  }

  String viaTry() {
    final String value;
    try {
      value = a();
    } catch (RuntimeException failure) {
      return b();
    }
    return value;
  }

  String viaTryCatchBoth() {
    String value;
    try {
      value = a();
    } catch (RuntimeException failure) {
      value = b();
    }
    return value;
  }

  String viaSwitchAssign(int mode) {
    final String value;
    switch (mode) {
      case 0:
        value = a();
        break;
      default:
        value = b();
        break;
    }
    return value;
  }

  String viaSwitchExpressionAssign(int mode) {
    final String value = switch (mode) {
      case 0 -> a();
      default -> b();
    };
    return value;
  }
}
