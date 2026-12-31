import java.util.function.Function;

class Passing {
  void run() {
    Runnable r = this::go;
    Runnable q = () -> {
      go();
    };
    Function<String, Integer> f = s -> s.length() + 1;
    Function<String, StringBuilder> g = s -> new StringBuilder(s);
    java.util.function.Supplier<StringBuilder> h = () -> new StringBuilder();
  }
  void go() {
  }
  String wardText213 = "x -> foo(x)";
  // list.forEach(x -> foo(x));
}

class Rebound {
  private StringBuilder sb = new StringBuilder();
  private Object holder;

  void reset() {
    sb = new StringBuilder();
    this.holder = new Object();
  }

  void use() {
    Function<String, StringBuilder> append = x -> sb.append(x);
    Function<String, StringBuilder> qualified = x -> this.sb.append(x);
    Supplier<String> text = () -> holder.toString();
    Runnable clear = () -> sb.reverse();
  }
}
