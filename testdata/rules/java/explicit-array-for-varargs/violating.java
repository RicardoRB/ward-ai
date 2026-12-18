import java.util.Arrays;
import java.util.List;

class Varargs {
  List<String> one() {
    return Arrays.asList(new String[] {"a", "b"});
  }

  List<String> two() {
    return List.of(new String[] {"a", "b"});
  }

  String three(int n) {
    return String.format("%s %s", new Object[] {n, n});
  }
}
