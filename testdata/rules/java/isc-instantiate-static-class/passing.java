
class Use {
  Object make() {
    Object a = new Counter();
    Object b = new Base();
    Object c = new Listener();
    Object d = new Fields();
    Object f = new Util() {};
    return a;
  }
}

class Util {
  static int helper() { return 1; }
}
class Counter {
  static int helper() { return 1; }
  int next() { return 2; }
}
class Root {
}
class Base extends Root {
  static int helper() { return 1; }
}
abstract class Listener {
  static int helper() { return 1; }
}
class Fields {
  int count;
  static int helper() { return 1; }
}
class Wiring {
  static int helper() { return 1; }
  Object client(final com.example.unknown.Settings settings) { return settings; }
}
class UseWiring {
  Object make() {
    return new Wiring().client(null);
  }
}
class UsedAsObject {
  static void expect(Object value) {}

  void run(java.util.List<Object> sink) {
    new Util();
    expect(new Util());
    unknown.Checks.present(new Util());
    sink.add(new Util());
    int hash = new Util().hashCode();
    String name = new Util().toString();
    boolean missing = new Util() == null;
    Util held = new Util();
    held.hashCode();
    expect(held);
    Util later;
    later = new Util();
    expect((later));
  }
}
