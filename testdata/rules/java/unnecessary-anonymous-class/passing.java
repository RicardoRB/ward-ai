import java.util.function.Function;
import java.util.function.Supplier;

class Lookups {
  private static final Function<String, Integer> LENGTH = String::length;

  private static final Supplier<String> NAME = () -> "name";

  // The anonymous class keeps state, so it is not only a function.
  private static final Function<String, Integer> COUNTING =
      new Function<String, Integer>() {
        private int calls;

        @Override
        public Integer apply(String value) {
          calls++;
          return calls;
        }
      };

  // A field that is not a constant is left to other rules.
  private Supplier<String> local = new Supplier<String>() {
    @Override
    public String get() {
      return "local";
    }
  };
}

final class QuotedAnonymous {
  // private static final Supplier<String> NAME = new Supplier<>() { };
  private String quoted = "private static final Supplier<String> NAME = new Supplier<>() { };";
}
