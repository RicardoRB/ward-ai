class Counter {
  private int total;
  private int limit;

  int count() { return total; }
  int size() { return limit; }
}

class Other {
  int count() { return 1; }
}

class Quoted {
  // private int count;
  private String label = "int count() { return 1; }";
  int total() { return 1; }
}

class Person {
  private final String name;
  private final long id;

  String name() {
    return name;
  }

  long id() {
    return this.id;
  }
}

record Pair(int first, int second) {
  int first() {
    return first;
  }
}

class Session {
  private String token;
  private int retries;

  String token() {
    if (token == null) {
      return "none";
    }
    return token;
  }

  Session token(String token) {
    this.token = token;
    return this;
  }

  int retries() {
    return retries;
  }

  void retries(int value) {
    retries = value;
  }
}
