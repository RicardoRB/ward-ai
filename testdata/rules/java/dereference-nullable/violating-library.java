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
}
