import org.jspecify.annotations.NullMarked;
import org.jspecify.annotations.Nullable;

@NullMarked
class Lookup {
  String find(String key) {
    if (key.isEmpty()) {
      return null;
    }
    return key;
  }

  @Nullable String declared() {
    return null;
  }
}
