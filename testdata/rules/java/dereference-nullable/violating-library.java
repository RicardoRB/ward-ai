package demo;

import java.lang.ref.WeakReference;
import java.util.HashMap;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

class Library {
  private final Map<String, String> map = new HashMap<>();

  int fromMap(String key) {
    return map.get(key).length();
  }

  String fromProperty() {
    return System.getProperty("app.name").trim();
  }

  String fromEnvironment() {
    return System.getenv("HOME").trim();
  }

  int fromDefault(Map<String, String> values) {
    return values.getOrDefault("key", null).length();
  }

  String fromResource() {
    return Library.class.getResource("a.txt").getPath();
  }

  String fromThrowable(Exception failure) {
    return failure.getMessage().trim();
  }

  Object fromReference(WeakReference<Object> reference) {
    return reference.get().hashCode();
  }

  int nullFunction(String key) {
    map.computeIfAbsent(key, k -> null);
    return map.get(key).length();
  }

  int functionThatCanReturnNull(String key) {
    map.computeIfAbsent(
        key,
        k -> {
          if (k.isEmpty()) {
            return null;
          }
          return "x";
        });
    return map.get(key).length();
  }

  int putNull(String key) {
    map.put(key, null);
    return map.get(key).length();
  }

  int putOtherKey(String key, String other) {
    map.put(key, "x");
    return map.get(other).length();
  }

  private static final Pattern OPTIONAL = Pattern.compile("^a(?<rest>b)?$");

  int otherKey(String key, String other) {
    map.computeIfAbsent(key, k -> "x");
    return map.get(other).length();
  }

  int otherMap(Map<String, String> values, String key) {
    map.computeIfAbsent(key, k -> "x");
    return values.get(key).length();
  }

  int optionalNamed(String text) {
    Matcher m = OPTIONAL.matcher(text);
    return m.matches() ? m.group("rest").length() : 0;
  }

  int optionalNumbered(String text) {
    Matcher m = Pattern.compile("a(b)?").matcher(text);
    m.matches();
    return m.group(1).length();
  }

  int alternative(String text) {
    Matcher m = Pattern.compile("(a)|(b)").matcher(text);
    m.matches();
    return m.group(1).length();
  }

  int insideOptional(String text) {
    Matcher m = Pattern.compile("x(?:y(z))*").matcher(text);
    m.matches();
    return m.group(1).length();
  }

  int unknownPattern(Pattern pattern, String text) {
    Matcher m = pattern.matcher(text);
    m.matches();
    return m.group(1).length();
  }

  int unknownGroup(String text) {
    Matcher m = Pattern.compile("(a)").matcher(text);
    m.matches();
    return m.group(2).length();
  }

  int assignedOptionalGroup(String text) {
    Matcher m;
    if ((m = Pattern.compile("a(b)?").matcher(text)).matches()) {
      return m.group(1).length();
    }
    return 0;
  }

  int assignedTwice(String text) {
    Matcher m;
    m = Pattern.compile("(a)").matcher(text);
    m = Pattern.compile("(a)?").matcher(text);
    m.matches();
    return m.group(1).length();
  }

  String packageOfArrayLiteral() {
    return String[].class.getPackage().getName();
  }

  String packageOfPrimitiveLiteral() {
    return int.class.getPackage().getName();
  }
}
