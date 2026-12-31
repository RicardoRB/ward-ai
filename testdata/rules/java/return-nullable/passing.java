import org.jspecify.annotations.NullMarked;
import org.jspecify.annotations.Nullable;

@NullMarked
class Names {
  private @Nullable String cached;

  @Nullable String first(@Nullable String name) {
    return name;
  }

  String second(@Nullable String name) {
    if (name == null) {
      return "";
    }
    return name;
  }

  int third() {
    return 0;
  }

  String fourth() {
    final Runnable run = () -> { return; };
    return "x";
  }
}

class Unmarked {
  String value() {
    return null;
  }
}

@NullMarked
class Qualified {
  private Qualified.@Nullable Inner kept;

  Qualified.@Nullable Inner inner() {
    return null;
  }

  java.util.@Nullable List<String> list() {
    return null;
  }

  static final class Inner {}
}

@NullMarked
final class Check {
  static void fail(String message) {
    throw new IllegalStateException(message);
  }

  String expect() {
    Check.fail("none");
    return null;
  }
}

@NullMarked
class Compat {
  @org.checkerframework.checker.nullness.compatqual.NullableDecl private String kept;

  @org.checkerframework.checker.nullness.compatqual.NullableDecl
  String kept() {
    return kept;
  }

  @org.checkerframework.checker.nullness.compatqual.NullableDecl
  String none() {
    return null;
  }
}

@NullMarked
class Kept {
  @org.jetbrains.annotations.Contract("!null -> !null")
  static @Nullable String trim(@Nullable String value) {
    return value;
  }

  @org.jetbrains.annotations.Contract(value = "null, _ -> null; !null, _ -> !null", pure = true)
  static @Nullable String join(@Nullable String value, @Nullable String tail) {
    return value;
  }

  String literal(@Nullable String tail) {
    return trim("a");
  }

  String nested(String value) {
    return trim(trim(value));
  }

  String second(String value) {
    return join(value, null);
  }

  String checked(@Nullable String value) {
    if (value == null) {
      return "";
    }
    return trim(value);
  }
}
