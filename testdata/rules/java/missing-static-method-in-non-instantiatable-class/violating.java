class Util {
  private Util() {}

  String name() {
    return "util";
  }
}

class Marked { // hit
  @Deprecated
  private Marked() {}

  String name() {
    return "marked";
  }
}

class OwnBuilder { // hit
  @Builder
  private OwnBuilder(String name) {}

  String name() {
    return "own";
  }
}

class OwnInject { // hit
  @org.example.Inject
  private OwnInject() {}

  String name() {
    return "own";
  }
}
