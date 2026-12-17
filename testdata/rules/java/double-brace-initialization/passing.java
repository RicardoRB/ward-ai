import java.util.HashMap;
import java.util.Map;

final class Maps {
  Map<String, Integer> counts() {
    Map<String, Integer> counts = new HashMap<>();
    counts.put("a", 1);
    return counts;
  }

  Object parse() {
    return new StringBuilder().append("function f() { { return 2 } }");
  }
  String wardText113 = "new ArrayList<>() {{ add(1); }}";
  // new ArrayList<>() {{ add(1); }};
}
