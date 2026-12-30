import java.util.ArrayList;
import java.util.List;

class ListRemovePassing {
  void byValue(List<Integer> values, int i) {
    values.remove(Integer.valueOf(i));
  }

  void boxed(List<Integer> values, Integer value) {
    values.remove(value);
  }

  void explicitIndex(List<Integer> values, Integer value) {
    values.remove(value.intValue());
  }

  void cast(List<Integer> values, long i) {
    values.remove((int) i);
  }

  void strings(List<String> values, int i) {
    values.remove(i);
  }

  void other(ArrayList<Long> values, int i) {
    values.remove(i);
  }
}

class Meant {
  void remove(List<Integer> values, int i) {
    values.remove(/* index */ i);
    values.remove(/* index= */ 1);
  }
}
