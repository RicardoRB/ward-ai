final class T {
  void run() {
    Sql.query(name());
    Sql.query("a" + name());
  }
}

final class U {
  void run(String typed) {
    Sql.all(List.of(typed, "b"));
    Sql.all(Lists.of("a"));
  }
}
