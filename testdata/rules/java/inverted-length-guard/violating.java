final class Check {
  private String text;

  String strip(String value, String head) {
    if (head != null && value.length() < head.length()) {
      return value.substring(head.length());
    }
    return value;
  }

  String stripTwice(String value, int cut) {
    if (value.length() < cut) {
      return value.substring(cut);
    }
    return value;
  }

  char charAfter(String value, int index) {
    if (value.length() <= index) {
      return value.charAt(index);
    }
    return '\0';
  }

  String viaLocal(String value, int cut) {
    final int size = value.length();
    if (size < cut) {
      return value.substring(cut);
    }
    return value;
  }

  String mirrored(String value, int cut) {
    if (cut > value.length()) {
      return value.substring(cut);
    }
    return value;
  }

  String elseOfCorrectGuard(String value, int cut) {
    if (value.length() >= cut) {
      return value.substring(cut);
    } else {
      return value.substring(cut);
    }
  }

  String ternary(String value, int cut) {
    return value.length() < cut ? value.substring(cut) : value;
  }

  String onField(int cut) {
    if (this.text.length() < cut) {
      return this.text.substring(cut);
    }
    return text;
  }
}
