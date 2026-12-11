package demo;

import java.util.Optional;

final class Lookups {
  // @Nullable Optional<String> doubles the absence
  static final String TEXT = "@Nullable Optional<String>";

  Optional<String> find() {
    return Optional.empty();
  }

  @Nullable String held;
}
