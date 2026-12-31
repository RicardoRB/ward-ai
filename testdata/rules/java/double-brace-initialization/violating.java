import java.util.HashMap;
import java.util.Map;

final class Maps {
  Map<String, Integer> counts() {
    return new HashMap<String, Integer>() {{
      put("a", 1);
    }};
  }
}

final class TwoBlocks {
  java.util.List<String> names() {
    return new java.util.ArrayList<>() {
      {
        add("a");
      }

      {
        add("b");
      }
    };
  }
}

class TwoBlocks {
  Object list = new ArrayList<String>() {{ add("a"); } ; { add("b"); }}; // BAD
}
