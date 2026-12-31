final class T extends Base {
  @Override @Inject void init() {}
}

final class Guiced extends Base {
  @Override @com.google.inject.Inject void init() {}
}
