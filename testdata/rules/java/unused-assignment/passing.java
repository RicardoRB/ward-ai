class Used {
  int compute() {
    return 1;
  }

  int used() {
    final int x = compute();
    return x;
  }
}

class Finally {
  void run() {}

  void end(final boolean failed) {}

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
  String pick(final String a, final String b) {
    return !a.isEmpty() ? null : b == null ? a : b;
  }

  String plain(final String a, final String b) {
    return a.isEmpty() ? null : b == null ? a : b;
  }

  String stored(final String a, final String b) {
    final String result = !a.isEmpty() ? null : b == null ? a : b;
    return result;
  }

  String viaArgument(final String arguments, final String other) {
    return !"short".equals(arguments) ? null : other == null ? arguments : other;
  }

  String viaLogical(final String preamble, final String term) {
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

  int viaSwitch(final boolean cond) {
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

  int viaSwitchExpression(final boolean cond) {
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

  String viaRead(final boolean cond) {
    final String value;
    if (cond) {
      value = a();
    } else {
      value = b();
    }
    return value;
  }

  String nested(final boolean first, final boolean second) {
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

  String viaElseIf(final int mode) {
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

  String viaSwitchAssign(final int mode) {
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

  String viaSwitchExpressionAssign(final int mode) {
    final String value = switch (mode) {
      case 0 -> a();
      default -> b();
    };
    return value;
  }
}
