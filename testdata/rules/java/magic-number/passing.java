import java.util.List;

class Passing {
  static final int LIMIT = 42;
  private final int[] table = {4, 5, 6};

  int next(int a) {
    final int scaled = (int) 3.5 + a * 3 - -4;
    final List<Integer> numbers = List.of(7, 8, Integer.valueOf(9));
    final int chosen = a > 10 ? 11 : 12;
    return a + 1 - 0 * 2 + (-1) + scaled + numbers.size();
  }
}

@interface Limit {
  int max() default 2048;
}
