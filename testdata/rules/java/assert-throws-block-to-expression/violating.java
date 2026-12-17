import static org.junit.Assert.assertThrows;

import java.util.ArrayList;
import java.util.List;

final class ListTest {
  void rejectsBadIndex() {
    List<String> list = new ArrayList<>();
    assertThrows(
        IndexOutOfBoundsException.class,
        () -> {
          list.get(3);
        });
  }
}
