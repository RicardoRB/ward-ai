package demo;

final class Service {
  // @Inject @AssistedInject on one constructor
  static final String TEXT = "@Inject @AssistedInject";

  @Inject
  Service() {}

  @AssistedInject
  Service(int first) {}
}
