package demo;

import java.util.Optional;

final class Lookups {
  @Nullable Optional<String> find() {
    return null;
  }

  @Nullable java.util.Optional<String> held;

  void take(@Nullable Optional<String> value) {}
}
