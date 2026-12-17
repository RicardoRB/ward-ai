import static org.junit.Assert.assertThrows;

import java.util.ArrayList;
import java.util.List;

final class ListTest {
  void rejectsBadIndex() {
    List<String> list = new ArrayList<>();
    assertThrows(IndexOutOfBoundsException.class, () -> list.get(3));
    assertThrows(IndexOutOfBoundsException.class, () -> {
      int index = 3;
      list.get(index);
    });
    other(IndexOutOfBoundsException.class, () -> {
      list.size();
    });
  }

  void other(Class<?> type, Runnable run) {}

  // assertThrows(X.class, () -> { a(); }) is only a comment
  String text = "assertThrows(X.class, () -> { a(); })";
}
