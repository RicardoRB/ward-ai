import org.jspecify.annotations.NullMarked;
import org.jspecify.annotations.Nullable;

@NullMarked
class Calls {
  Calls(String label) {}

  void take(String value, @Nullable String other) {}

  void take(String value, String other, String third) {}
  void take(String value, String other, @Nullable String third) {}

  void run(@Nullable String maybe) {
    take("a", null);
    if (maybe != null) {
      take(maybe, maybe);
    }
    take(null, "", "");
    other(null);
  }

  void other(@Nullable String value) {}
}

@NullMarked
class Remote {
  void run() {
    Helpers.send("/x", null);
    Library.send("/x", null);
  }
}

@NullMarked
class Compat {
  void take(@org.checkerframework.checker.nullness.compatqual.NullableDecl String value) {}

  void run() {
    take(null);
  }
}

@NullMarked
class Kept {
  @org.jetbrains.annotations.Contract("!null -> !null")
  static @Nullable String trim(@Nullable String value) {
    return value;
  }

  void take(String value) {}

  void run(String value) {
    take(trim("a"));
    take(trim(value));
  }
}
