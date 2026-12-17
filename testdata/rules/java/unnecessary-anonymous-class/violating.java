import java.util.function.Function;
import java.util.function.Supplier;

class Lookups {
  private static final Function<String, Integer> LENGTH =
      new Function<String, Integer>() {
        @Override
        public Integer apply(String value) {
          return value.length();
        }
      };

  static final Supplier<String> NAME = new Supplier<>() {
    @Override
    public String get() {
      return "name";
    }
  };
}
