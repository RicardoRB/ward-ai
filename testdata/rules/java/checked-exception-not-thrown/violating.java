import java.io.IOException;

class Checker {
  private void validate(String value) throws IOException {
    if (value.isEmpty()) {
      throw new IllegalArgumentException("empty");
    }
  }
}
