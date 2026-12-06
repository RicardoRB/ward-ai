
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
