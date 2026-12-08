// passes
final class Check {
  int test(boolean flag) {
    String name = null;
    if (flag) {
      name = "x";
    }
    if (name != null) {
      return name.length();
    }
    String other = "y";
    return other.length();
  }
}

final class Guarded {
  boolean andAssign(boolean flag, java.io.File home) {
    java.io.File secrets = null;
    boolean present = flag && (secrets = new java.io.File(home, "s")).exists();
    if (present) {
      return secrets.canRead();
    }
    return false;
  }

  int orAssign(boolean flag) {
    String s = null;
    boolean b = flag || (s = "x").isEmpty();
    return s.length();
  }

  int ternary(boolean flag) {
    String s = null;
    String t = flag ? (s = "x") : "y";
    return s.length();
  }

  int inIf(boolean flag, String v) {
    String s = null;
    if (flag && (s = v) != null) {
      return s.length();
    }
    return 0;
  }
}

final class Required {
  int viaSupplier() {
    Exception refused = null;
    try {
      java.util.Objects.hash(1);
    } catch (RuntimeException e) {
      refused = e;
    }
    java.util.Objects.requireNonNull(refused, () -> "never refused");
    return refused.getMessage().length();
  }

  int viaMessage() {
    Exception refused = null;
    try {
      java.util.Objects.hash(1);
    } catch (RuntimeException e) {
      refused = e;
    }
    java.util.Objects.requireNonNull(refused, "never refused");
    return refused.getMessage().length();
  }

  int viaPlain() {
    Exception refused = null;
    try {
      java.util.Objects.hash(1);
    } catch (RuntimeException e) {
      refused = e;
    }
    java.util.Objects.requireNonNull(refused);
    return refused.getMessage().length();
  }

  // A loop that a null test ends, whose body assigns the tested variable in a catch, inside a try
  // with a finally: its facts used to change on every pass, so solving it never ended.
  int untilRefused(java.util.function.Supplier<Object> builder) {
    java.util.List<Object> held = new java.util.ArrayList<>();
    try {
      Exception refused = null;
      long waited = 0;
      for (int i = 0; i < 10 && refused == null; i++) {
        long start = System.nanoTime();
        try {
          held.add(builder.get());
        } catch (RuntimeException e) {
          refused = e;
          waited = System.nanoTime() - start;
        }
      }
      note(refused);
      return refused.getMessage().length() + (int) waited;
    } finally {
      held.clear();
    }
  }

  void note(Object value) {}
}
