import org.jspecify.annotations.NullMarked;
import org.jspecify.annotations.Nullable;

@NullMarked
class Lookup {
  @Nullable String find(String key) {
    return key.isEmpty() ? null : key;
  }

  String name() {
    Runnable r = () -> {
      return;
    };
    Object o = new Object() {
      Object make() {
        return null;
      }
    };
    // return null; in a comment
    String text = "return null;";
    return text;
  }

  void nothing() {
    return;
  }

  int number() {
    return 0;
  }

  @Nullable String bare() {
    return null;
  }
}
