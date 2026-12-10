import org.jspecify.annotations.NullMarked;
import org.jspecify.annotations.Nullable;

@NullMarked
class Deref {
  private @Nullable String cached;

  int first(@Nullable String name) {
    if (name == null) {
      return 0;
    }
    return name.length();
  }

  int second(String name) {
    return name.length();
  }

  @Nullable String find() {
    return null;
  }

  int third() {
    final String found = find();
    return found == null ? 0 : found.length();
  }
}

@NullMarked
class Shadow {
  private @Nullable String name;

  int fromLocal(@Nullable String other) {
    String name = other != null ? other : "x";
    return name.length();
  }
}

@NullMarked
class Guarded {
  private @Nullable String text;

  int length() {
    if (StringUtils.hasText(text)) {
      return text.length();
    }
    return 0;
  }
}

final class StringUtils {
  private StringUtils() {}

  static boolean hasText(@Nullable String value) {
    return value != null && !value.isBlank();
  }
}
