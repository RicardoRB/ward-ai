import java.util.List;
import java.util.regex.Pattern;

class Violating {
  void each(List<String> lines) {
    for (String line : lines) {
      if (digits().matcher(line).matches()) {
        continue;
      }
    }
    int i = 0;
    while (i < 3) {
      this.digits();
      i++;
    }
  }

  private Pattern digits() {
    return Pattern.compile("[0-9]+");
  }
}
