final class Params {
  int add(int goodName) {
    return goodName;
  }
  String label(Params owner, String text) {
    return text;
  }
}

final class Unnamed {
  java.util.function.BiConsumer<String, String> first() {
    return (String kept, String _) -> use(kept);
  }

  void use(String value) {}
}
