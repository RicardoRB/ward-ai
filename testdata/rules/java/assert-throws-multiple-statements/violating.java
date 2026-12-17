import static org.junit.Assert.assertThrows;

import java.util.ArrayList;
import java.util.List;

final class ListTest {
  void rejectsBadIndex() {
    assertThrows(
        IndexOutOfBoundsException.class,
        () -> {
          List<String> list = new ArrayList<>();
          list.get(3);
        });
  }
}
