import java.util.Arrays;
import java.util.List;

class Varargs {
  List<String> one() {
    return Arrays.asList("a", "b");
  }

  List<int[]> primitive() {
    return Arrays.asList(new int[] {1, 2});
  }

  List<String> sized(int n) {
    return Arrays.asList(new String[n]);
  }

  String format(Object[] values) {
    return String.format("%s %s", values);
  }
}
