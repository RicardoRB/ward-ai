import java.util.List;
import java.util.Optional;
import org.example.Matchers;

class Lookups {
  private Optional<String> name;

  Object streamOfOptionals(List<String> values) {
    return values.stream().map(value -> Optional.of(value)).toList();
  }

  Object matcher(Matcher matcher) {
    return matcher.transform(value -> Optional.of(value));
  }

  Object project(Box name) {
    return name.map(value -> Optional.of(value));
  }

  Object unknown() {
    return Matchers.named().transform(value -> Optional.of(value));
  }

  Object shadowed(Box name) {
    return name.map(value -> Optional.ofNullable(value));
  }

  Object guavaFunction() {
    return this.name.map(value -> com.google.common.base.Optional.of(value));
  }

  static final class Matcher {
    Object transform(java.util.function.Function<String, Optional<String>> function) {
      return function.apply("");
    }
  }

  static final class Box {
    Object map(java.util.function.Function<String, Optional<String>> function) {
      return function.apply("");
    }
  }
}
