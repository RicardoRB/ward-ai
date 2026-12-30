package demo;

import java.util.Arrays;
import java.util.List;

final class Lists {
  // Arrays.asList(numbers) with an int array
  static final String TEXT = "Arrays.asList(numbers)";

  List<Integer> boxed(Integer[] numbers) {
    return Arrays.asList(numbers);
  }

  List<Integer> items() {
    return Arrays.asList(1, 2, 3);
  }
}

final class Pairs {
  List<int[]> both(int[] first, int[] second) {
    return Arrays.asList(first, second);
  }
}
