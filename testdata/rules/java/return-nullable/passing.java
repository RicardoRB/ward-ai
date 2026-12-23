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
