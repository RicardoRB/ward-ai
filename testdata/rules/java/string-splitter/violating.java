import java.util.regex.Pattern;

final class Splits {
  String[] literal() {
    return "a,b".split(",");
  }

  String[] variable(String text, Pattern pattern) {
    String[] first = text.split(",");
    String[] second = pattern.split(text);
    return first;
  }
}
