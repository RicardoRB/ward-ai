import org.jspecify.annotations.NullMarked;
import org.jspecify.annotations.Nullable;

@NullMarked
class Names {
  private @Nullable String cached;

  String first(@Nullable String name) {
    if (name == null) {
      return null;
    }
    return name;
  }

  String second(@Nullable String name) {
    return name;
  }

  String third() {
    return cached;
  }

  @Nullable String fourth() {
    return null;
  }
}

@NullMarked
class Qualified {
  Qualified.Inner inner() {
    return null;
  }

  java.lang.@Nullable String[] names() {
    return null;
  }

  static final class Inner {}
}

@NullMarked
final class Check {
  static void failWhen(boolean bad) {
    if (bad) {
      throw new IllegalStateException();
    }
  }

  String expect(boolean bad) {
    Check.failWhen(bad);
    return null;
  }
}

@NullMarked
class Compat {
  String echo(@org.checkerframework.checker.nullness.compatqual.NullableDecl String value) {
    return value;
  }
}

@NullMarked
class Kept {
  @org.jetbrains.annotations.Contract("!null -> !null")
  static @Nullable String trim(@Nullable String value) {
    return value;
  }

  String passed(@Nullable String value) {
    return trim(value); // hit
  }

  String literal() {
    return trim(null); // hit
  }

  String nested(@Nullable String value) {
    return trim(trim(value)); // hit
  }
}

@NullMarked
class Branches {
  @org.jetbrains.annotations.Contract("!null -> !null")
  static @Nullable String keep(@Nullable String value) {
    return value;
  }

  void take(String value) {}

  String either(boolean flag) {
    return keep(flag ? null : "a"); // hit
  }

  String casted() {
    return keep((String) null); // hit
  }

  String grouped(boolean flag, @Nullable String maybe) {
    return keep((flag ? "a" : maybe)); // hit
  }
}

@NullMarked
class OnOnePath {
  private @Nullable String cached;

  @EnsuresNonNull("cached")
  void fill() {
    cached = "a";
  }

  String maybe(boolean flag) {
    if (flag) {
      fill();
    }
    return cached; // hit
  }
}
