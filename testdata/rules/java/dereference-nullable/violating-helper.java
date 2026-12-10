import org.jspecify.annotations.NullMarked;
import org.jspecify.annotations.Nullable;

@NullMarked
class Unguarded {
  private @Nullable String text;

  int length() {
    if (Strings.hasText(text)) {
      return text.length();
    }
    return 0;
  }
}
