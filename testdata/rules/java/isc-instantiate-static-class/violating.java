class Use {
  Object make() {
    return new Util();
  }
}

class Util {
  static int helper() { return 1; }
}
class Keeps {
  Util field = new Util();
  Util other;

  void run(java.util.List<Util> all) {
    keep(new Util());
    all.add(new Util());
    new Util().helper();
    Util returned = new Util();
    Util called = new Util();
    called.helper();
    Util unread = new Util();
    other = new Util();
    use(returned);
  }

  void keep(Util value) {}

  Util use(Util value) {
    return value;
  }

  Util make() {
    Util kept = new Util();
    return kept;
  }
}
