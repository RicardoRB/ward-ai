import java.util.function.Consumer;
import java.util.function.Function;
import java.util.function.IntFunction;
import java.util.function.Supplier;

class Clash {
  void apply(Function<String, Integer> f) {}

  void apply(IntFunction<String> f) {}

  void run(Function<String, String> f) {}

  void run(Consumer<String> c) {}

  void get(String name, Supplier<String> s) {}

  void get(String name, Runnable r) {}

  void visit(Visitor visitor) {}

  void visit(Consumer<String> consumer) {}
}

interface Visitor {
  void accept(String name);
}
