package demo;

final class Factory {
  Object create(Class<?> type) throws Exception {
    return type.newInstance();
  }
}
