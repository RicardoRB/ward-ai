import java.util.function.BiFunction;
import java.util.function.Function;
import java.util.function.IntFunction;
import java.util.function.Supplier;

class ClashPassing {
  void apply(Function<String, Integer> f) {}

  void apply(BiFunction<String, String, Integer> f) {}

  void apply(String name, Function<String, Integer> f) {}

  void same(Function<String, Integer> f) {}

  void same(Function<String, String> f) {}

  void other(Function<String, Integer> f) {}

  void another(IntFunction<String> f) {}

  void mixed(String name, Function<String, Integer> f) {}

  void mixed(int count, IntFunction<String> f) {}

  void plain(String name) {}

  void plain(Integer count) {}

  void supplier(Supplier<String> s) {}

  void supplier(String s) {}

  void release(AutoCloseable resource) {}

  void release(Iterable<AutoCloseable> resources) {}

  void shut(java.io.Closeable resource) {}

  void shut(AutoCloseable resource) {}

  void order(Comparable<String> value) {}

  void order(Function<String, Integer> value) {}
}
