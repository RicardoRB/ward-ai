// passes
final class Check {
  @javax.annotation.Nonnull
  String name;
  @javax.annotation.Nonnull
  String label = "x";
  @javax.annotation.Nonnull
  final String fixed;
  String plain;

  Check() {
    this.name = "x";
    this.fixed = "y";
  }

  Check(int size) {
    this();
  }
}

final class ByHelper {
  @javax.annotation.Nonnull
  private String name;
  @javax.annotation.Nonnull
  private String label;

  ByHelper() {
    init();
  }

  private void init() {
    name = "x";
    this.more();
  }

  private void more() {
    label = "y";
  }
}

class Open {
  @javax.annotation.Nonnull
  private String name;

  Open() {
    init("x");
  }

  final void init(String value) {
    name = value;
  }
}

class Injected {
  @javax.inject.Inject
  @javax.annotation.Nonnull
  private String name;

  @org.springframework.beans.factory.annotation.Autowired
  @javax.annotation.Nonnull
  private String other;

  Injected() {}
}
