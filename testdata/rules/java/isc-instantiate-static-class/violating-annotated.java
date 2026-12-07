class Use {
  // an annotation does not make the instance carry anything
  Object make() {
    // nothing else
    return new Annotated();
  }
}

@Deprecated
class Annotated {
  static int helper() { return 1; }
}
