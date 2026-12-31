package demo;

import java.util.Arrays;
import java.util.List;

final class Lists {
  List<int[]> wrap(int[] numbers) {
    return Arrays.asList(numbers);
  }
}

final class Mixed {
  List<Object> mixed(int[] numbers) {
    return Arrays.asList(numbers, "total");
  }
}
