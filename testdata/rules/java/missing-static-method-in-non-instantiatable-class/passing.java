class Util {
  private Util() {}

  static Util create() {
    return new Util();
  }
}

class Outer {
  static final class Builder {
    private Builder() {}

    String name() {
      return "builder";
    }
  }

  Builder builder() {
    return new Builder();
  }
}

final class QuotedJavaMissingStaticMethodInNonInstantiatableClass {
  // class Util {
  private String quoted = "class Util {";
}

class Wired {
  @org.springframework.beans.factory.annotation.Autowired
  private Wired(Object dependency) {}

  void run() {}
}

class Built {
  private final String name;

  @lombok.Builder
  private Built(String name) {
    this.name = name;
  }
}

class Provided {
  @javax.inject.Inject
  private Provided() {}
}
