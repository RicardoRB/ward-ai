import java.util.Map;
import java.util.Objects;
import java.util.concurrent.ConcurrentHashMap;
import org.jspecify.annotations.NullMarked;
import org.jspecify.annotations.Nullable;

@NullMarked
class Callers {
  private final @Nullable Registry registry;
  private final Map<String, Client> cache = new ConcurrentHashMap<>();

  Callers(@Nullable Registry registry) {
    this.registry = registry;
  }

  Client viaLambda(String name) {
    return cache.computeIfAbsent(
        name,
        key -> {
          if (registry == null) {
            return fallback();
          }
          return build(key);
        });
  }

  Client viaEarlyReturn(String name) {
    if (registry == null) {
      return fallback();
    }
    return build(name);
  }

  Client viaThrow(String name) {
    if (this.registry == null) {
      throw new IllegalStateException("no registry");
    }
    return this.build(name);
  }

  Client viaRequire(String name) {
    Objects.requireNonNull(registry);
    return build(name);
  }

  Client viaBranch(String name) {
    if (registry != null) {
      return build(name);
    }
    return fallback();
  }

  private Client build(String key) {
    return registry.create(key);
  }

  private Client fallback() {
    return new Client();
  }

  interface Registry {
    Client create(String key);
  }

  static class Client {}
}
