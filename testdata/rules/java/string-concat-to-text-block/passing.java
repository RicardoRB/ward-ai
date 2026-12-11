class Sample {
  String a(String name) {
    return "hello " + name + "\n";
  }

  String b() {
    return "one" + "two";
  }

  String c() {
    return "single\n";
  }

  String d() {
    return """
        select name
        from users
        """;
  }

  // return "a\n" + "b\n";
  String e = "x\n + y\n";
}
