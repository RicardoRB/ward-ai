package sample;

class Sample {
  void run(Other other) {
    other.get().use();
  }
}

class Other {
  Result get() { return null; }
  String getName() { return ""; }
  Other with() { return this; }
  void use() {}
  java.util.Optional<String> find() { return null; }
}
class Result {
  void use() {}
}
record Point(int x) {
  Result scale() { return null; }
}
