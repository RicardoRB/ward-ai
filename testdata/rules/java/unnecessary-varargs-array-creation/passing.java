import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

final class Lists {
  List<String> pair() {
    return Arrays.asList("a", "b");
  }

  List<int[]> primitive() {
    return Arrays.asList(new int[] {1, 2});
  }

  void notVarargs(List<int[]> regions) {
    regions.add(new int[] {1, 2});
    new ArrayList<int[]>().add(new int[] {3, 4});
  }

  List<String[][]> element() {
    return Arrays.asList(new String[][] {{"a"}});
  }
}

final class Chosen {
  static void flags(boolean... values) {}

  static void flags(Boolean... values) {}

  static void some(Object... values) {}

  void run() {
    flags(new boolean[] {true});
    some(new Object[] {null});
  }
}

final class Joined {
  static <T> T[] join(T[] first, T... rest) {
    return first;
  }

  Number[] run() {
    return join(new Number[] {1}, new Long[] {2L});
  }
}
