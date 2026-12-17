package demo;

import java.util.HashMap;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

class Library {
  private final Map<String, String> map = new HashMap<>();

  int checkedKey(String key) {
    if (map.containsKey(key)) {
      return map.get(key).length();
    }
    return 0;
  }

  int checkedValue(String key) {
    if (map.get(key) != null) {
      return map.get(key).length();
    }
    return 0;
  }

  int withDefault(Map<String, String> values) {
    return values.getOrDefault("key", "none").length();
  }

  int viaLocal(String key) {
    final String value = map.get(key);
    return value == null ? 0 : value.length();
  }

  int unknownReceiver(Registry registry) {
    return registry.get("key").length();
  }

  private static final Pattern BEARER = Pattern.compile("^Bearer\\s+(?<token>\\S+.*)$");

  // computeIfAbsent leaves a mapping for the same key on the same map.
  int computed(String key) {
    map.computeIfAbsent(key, k -> "x");
    return map.get(key).length();
  }

  int computedExpression(Map<String, String> values, String word) {
    values.computeIfAbsent(word.substring(0, 1), k -> "x");
    return values.get(word.substring(0, 1)).length();
  }

  int stored(String key) {
    map.put(key, "x");
    return map.get(key).length();
  }

  // A group that every match passes through is never null.
  String requiredNamed(String header) {
    Matcher m = BEARER.matcher(header);
    if (!m.matches()) {
      return null;
    }
    return m.group("token").trim();
  }

  int requiredNumbered(String text) {
    Matcher m = Pattern.compile("(\\d+)-(\\w+)(?:x|y)").matcher(text);
    m.find();
    return m.group(1).length() + m.group(2).length() + m.group(0).length();
  }

  int requiredQuantified(String text) {
    Matcher m = Pattern.compile("(?i)((a)+)b").matcher(text);
    m.find();
    return m.group(1).length() + m.group(2).length();
  }

  // A test assertion, or a validator that throws, leaves the value non-null for the rest of the method.
  String assertedCause(Exception e) {
    assertNotNull(e.getCause());
    return e.getCause().getMessage();
  }

  // The matcher is declared apart and assigned once; group 1 is the outer group and always takes part.
  int assignedMatcher(String arg) {
    Matcher first, second;
    if ((first = STEP.matcher(arg)).matches()) {
      return first.group(1).length();
    }
    return 0;
  }

  String assertedType(Exception e) {
    assertInstanceOf(IllegalStateException.class, e.getCause());
    return e.getCause().getMessage();
  }

  private static final Pattern STEP = Pattern.compile("((a)?(b)?)n(c)?");

  // A class literal of a named class has a package.
  String packageOfLiteral() {
    return Library.class.getPackage().getName();
  }

  interface Registry {
    String get(String key);
  }
}
