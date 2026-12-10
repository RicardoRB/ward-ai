package sample;

class Sample {
  void run(Other other) {
    use(other.get());
    this.get().use();
  }
  void more(Other other, java.util.List<String> names, Point point) {
    other.getName().trim();
    other.with().use();
    names.stream().count();
    point.scale().use();
    other.find().isPresent();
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
class Remote {
  Result pull(final com.example.unknown.Session session) { return null; }
}
class Reader {
  void read(Remote remote) {
    remote.pull(null).use();
  }
}
