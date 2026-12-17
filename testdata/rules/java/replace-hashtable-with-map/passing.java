import java.util.HashMap;
import java.util.Map;

final class Cache {
  Map<String, String> entries = new HashMap<>();
}

final class QuotedJavaReplaceHashtableWithMap {
  // Hashtable<String, String> entries;
  private String quoted = "Hashtable<String, String> entries;";
}
