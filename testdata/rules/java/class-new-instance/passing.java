package demo;

final class Factory {
  // type.newInstance() hides checked exceptions
  static final String TEXT = "type.newInstance()";

  Object create(Class<?> type) throws Exception {
    return type.getDeclaredConstructor().newInstance();
  }
}
