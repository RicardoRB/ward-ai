final class T extends Base {
  @Override void init() {}
}

final class Own extends Base {
  @interface Inject {}

  @Inject @Override void init() {} // hit
}
