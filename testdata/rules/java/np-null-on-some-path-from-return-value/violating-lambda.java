import java.util.function.Supplier;

class Lookup {
  String find(String key) {
    Supplier<String> inner = () -> {
      return "x";
    };
    if (key.isEmpty()) {
      return null;
    }
    return inner.get();
  }

  int size(String key) {
    return find(key).length();
  }
}
