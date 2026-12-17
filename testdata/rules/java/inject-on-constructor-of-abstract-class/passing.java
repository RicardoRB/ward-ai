package demo;

abstract class Plain {
  // @Inject on an abstract constructor is never used
  static final String TEXT = "@Inject";

  Plain() {}
}

final class Concrete {
  @Inject
  Concrete() {}
}
