import java.util.function.Function;

class Passing {
  void method(int a) {
    assert a > 0 : "positive";
  }

  Function<Passing, String> reference() {
    return Passing::toString;
  }
}
