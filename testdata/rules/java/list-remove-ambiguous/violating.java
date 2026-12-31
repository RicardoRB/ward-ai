import java.util.ArrayList;
import java.util.List;

class ListRemove {
  void remove(List<Integer> values, int i) {
    values.remove(i);
  }

  void literal(ArrayList<Integer> values) {
    values.remove(1);
  }
}

class OtherLabel {
  void remove(List<Integer> values, int i) {
    values.remove(/* element */ i);
  }
}

class NotTheLabel {
  void remove(List<Integer> values, int i) {
    values.remove(/* indexes */ i);
  }
}
