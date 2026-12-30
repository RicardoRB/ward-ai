final class Check {
  @javax.annotation.Nonnull
  String name;

  Check() {
  }
}

class Overridable {
  @javax.annotation.Nonnull
  private String name;

  Overridable() {
    init();
  }

  void init() {
    name = "x";
  }
}

final class Elsewhere {
  @javax.annotation.Nonnull
  private String name;

  Elsewhere(Elsewhere other) {
    other.init();
  }

  private void init() {
    name = "x";
  }
}

final class Shadowed {
  @javax.annotation.Nonnull
  private String name;

  Shadowed() {
    init("x");
  }

  private void init(String name) {
    name = "y";
  }
}

final class OtherArity {
  @javax.annotation.Nonnull
  private String name;

  OtherArity() {
    init();
  }

  private void init() {}

  private void init(int size) {
    name = "x";
  }
}

final class Later {
  @javax.annotation.Nonnull
  private String name;

  Later() {
    Runnable r = () -> init();
  }

  private void init() {
    name = "x";
  }
}

final class OwnInject {
  @interface Inject {}

  @Inject
  @javax.annotation.Nonnull
  private String name;

  OwnInject() {}
}

final class Optional {
  @org.springframework.beans.factory.annotation.Autowired(required = false)
  @javax.annotation.Nonnull
  private String name;

  Optional() {}
}

final class OwnAutowired {
  @Autowired
  @javax.annotation.Nonnull
  private String name;

  OwnAutowired() {}
}

final class HelperSometimes {
  @javax.annotation.Nonnull
  private String name;

  HelperSometimes(boolean named) {
    if (named) {
      fill();
    }
  }

  private void fill() {
    name = "x";
  }
}

final class HelperSetsSometimes {
  @javax.annotation.Nonnull
  private String name;

  HelperSetsSometimes(boolean named) {
    fill(named);
  }

  private void fill(boolean named) {
    if (!named) {
      return;
    }
    name = "x";
  }
}
