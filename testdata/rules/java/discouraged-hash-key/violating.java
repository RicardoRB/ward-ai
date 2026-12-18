import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Set;

class HashKeys {
  void keys() {
    Map<Number, String> a = new HashMap<Number, String>();
    Map<Integer, String> b = new LinkedHashMap<Integer, String>();
    Set<Long> c = new HashSet<Long>();
  }
}
