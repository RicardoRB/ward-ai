import java.util.regex.Pattern;

final class Splits {
  String[] literal() {
    return "a,b".split(",", -1);
  }

  String[] variable(String text, Pattern pattern) {
    String[] first = text.split(",", -1);
    String[] second = pattern.split(text, -1);
    return first;
  }
}
