import java.util.List;

final class Helpers {
  int total(List<Integer> values) {
    int sum = 0;
    for (int i = 0; i < values.size(); i++) {
      sum += values.get(i);
    }
    return sum;
  }
}
