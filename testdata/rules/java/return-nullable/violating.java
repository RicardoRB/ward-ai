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
