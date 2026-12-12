import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

final class Factors {
  List<Integer> of(int n) {
    if (n < 2) {
      return Collections.emptyList();
    }
    return new ArrayList<>();
  }
}
