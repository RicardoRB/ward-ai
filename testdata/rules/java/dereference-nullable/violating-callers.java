import java.util.List;
import java.util.function.Function;
import org.jspecify.annotations.NullMarked;
import org.jspecify.annotations.Nullable;

@NullMarked
class Callers {
  private final @Nullable Registry registry;

  Callers(@Nullable Registry registry) {
    this.registry = registry;
  }

  Client guarded(String name) {
    if (registry == null) {
      return fallback();
    }
    return build(name);
  }

  Client unguarded(String name) {
    return build(name);
  }

  private Client build(String key) {
    return registry.create(key);
  }

  Client guardedPublic(String name) {
    if (registry == null) {
      return fallback();
    }
    return open(name);
  }

  public Client open(String name) {
    return registry.create(name);
  }

  Client guardedReference(String name) {
    if (registry == null) {
      return fallback();
    }
    return viaReference(name);
  }

  List<Client> mapped(List<String> names) {
    return names.stream().map(this::viaReference).toList();
  }

  private Client viaReference(String name) {
    return registry.create(name);
  }

  Function<String, Client> escaped() {
    if (registry == null) {
      return key -> fallback();
    }
    return key -> viaEscape(key);
  }

  Client guardedOnlyInLambda(List<String> names) {
    names.forEach(
        key -> {
          if (registry == null) {
            return;
          }
          viaLambda(key);
        });
    return viaLambda("x");
  }

  private Client viaEscape(String name) {
    return registry.create(name);
  }

  private Client viaLambda(String name) {
    return registry.create(name);
  }

  private Client fallback() {
    return new Client();
  }

  interface Registry {
    Client create(String key);
  }

  static class Client {}
}

@NullMarked
class Reassigned {
  private @Nullable Registry registry;

  Client run(String name) {
    if (registry == null) {
      return null;
    }
    registry = null;
    return reset(name);
  }

  private Client reset(String name) {
    return registry.create(name);
  }

  interface Registry {
    Client create(String key);
  }

  static class Client {}
}
