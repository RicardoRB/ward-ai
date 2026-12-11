package demo;

import java.util.List;

final class Loader {
  // <T> T load()
  static final String TEXT = "<T> T load()";

  <T> T echo(T value) {
    return value;
  }

  <T> List<T> empty() {
    return List.of();
  }

  <T extends Number> T first(Class<T> type) {
    return null;
  }

  <T, U extends T> T pick(U value) {
    return value;
  }
}
