import java.util.HashMap;
import java.util.HashSet;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;

class HashKeysPassing {
  void keys() {
    Map<String, Number> a = new HashMap<String, Number>();
    Map<Number, String> b = new TreeMap<Number, String>();
    Set<String> c = new HashSet<String>();
    Object d = new Object();
  }
}
