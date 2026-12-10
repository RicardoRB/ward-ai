import java.nio.charset.StandardCharsets;

final class Check {
  byte[] bytes(String text) {
    return text.getBytes(StandardCharsets.UTF_8);
  }

  String named(byte[] data) throws Exception {
    return new String(data, "UTF-8");
  }

  String explicit(byte[] data) {
    return new String(data, StandardCharsets.UTF_8);
  }

  String slice(byte[] data) {
    return new String(data, 1, 2, StandardCharsets.UTF_8);
  }

  String fromChars(char[] chars) {
    return new String(chars);
  }

  String copy(String other) {
    return new String(other);
  }

  String fromText(String text) {
    return new String(text.toCharArray());
  }

  String fromCodePoint(int point) {
    return new String(Character.toChars(point));
  }
  // Part is a type of this project, not java.lang.String,
  // and Ledger is no Reader.
  //
  byte[] part(Part part) {
    return part.getBytes();
  }
  Object reader(String path) throws Exception {
    return new Ledger(path);
  }
}

final class Part {
  byte[] getBytes() {
    return new byte[0];
  }
}

final class Ledger {
  Ledger(String path) {}
}
