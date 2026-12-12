import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

final class Factors {
  List<Integer> none() {
    return Collections.emptyList();
  }

  List<Integer> fresh(int n) {
    if (n < 2) {
      return new ArrayList<>();
    }
    return new ArrayList<>(n);
  }

  List<Integer> frozen(int n) {
    if (n < 2) {
      return Collections.emptyList();
    }
    return List.of(n);
  }

  Object other(int n) {
    // return Collections.emptyList(); return new ArrayList<>();
    String text = "return Collections.emptyList(); return new ArrayList<>();";
    return text;
  }
}
