import org.jspecify.annotations.NullMarked;
import org.jspecify.annotations.Nullable;

@NullMarked
class Returns {
  List<@Nullable String> first(List<String> plain) {
    return plain;
  }

  List<String> second(List<String> plain) {
    return plain;
  }
}

@NullMarked
class Wildcards {
  List<?> any(List<@Nullable String> maybe) {
    return maybe;
  }

  List<? extends @Nullable String> upper(List<@Nullable String> maybe) {
    return maybe;
  }
}
