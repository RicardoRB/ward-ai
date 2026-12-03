final class Check {
  private String text;

  String correct(String value, int cut) {
    if (value.length() >= cut) {
      return value.substring(cut);
    }
    return value;
  }

  String strictlyLonger(String value, int cut) {
    if (value.length() > cut) {
      return value.substring(cut);
    }
    return value;
  }

  String negated(String value, int cut) {
    if (!(value.length() < cut)) {
      return value.substring(cut);
    }
    return value;
  }

  String earlyReturn(String value, int cut) {
    if (value.length() < cut) {
      return value;
    }
    return value.substring(cut);
  }

  String earlyThrow(String value, int cut) {
    if (value.length() < cut) {
      throw new IllegalArgumentException("short");
    }
    return value.substring(cut);
  }

  String differentReceiver(String value, String other, int cut) {
    if (value.length() < cut) {
      return other.substring(cut);
    }
    return value;
  }

  String differentIndex(String value, int cut, int other) {
    if (value.length() < cut) {
      return value.substring(other);
    }
    return value;
  }

  String startsWith(String value, String prefix) {
    if (value.startsWith(prefix)) {
      return value.substring(prefix.length());
    }
    return value;
  }

  String emptyTail(String value, int cut) {
    if (value.length() <= cut) {
      return value.substring(cut);
    }
    return value;
  }

  String eitherCondition(String value, int cut, boolean force) {
    if (value.length() < cut || force) {
      return value.substring(cut);
    }
    return value;
  }

  String reassignedFirst(String value, String pad, int cut) {
    if (value.length() < cut) {
      value = value + pad;
      return value.substring(cut);
    }
    return value;
  }

  String indexChanged(String value, int cut) {
    if (value.length() < cut) {
      cut = 0;
      return value.substring(cut);
    }
    return value;
  }

  String untilTheEnd(String value, int cut) {
    if (value.length() < cut) {
      return value.substring(0, value.length());
    }
    return value;
  }

  String sideEffects(java.util.Iterator<String> parts, String value) {
    if (value.length() < parts.next().length()) {
      return value.substring(parts.next().length());
    }
    return value;
  }

  String ternaryCorrect(String value, int cut) {
    return value.length() >= cut ? value.substring(cut) : value;
  }

  String elseOfWrongWay(String value, int cut) {
    if (value.length() < cut) {
      return value;
    } else {
      return value.substring(cut);
    }
  }

  String reassignedLocal(String value, int cut) {
    int size = value.length();
    size = size + 1;
    if (size < cut) {
      return value.substring(cut);
    }
    return value;
  }

  String text(int cut) {
    if (text.length() < cut) {
      return text;
    }
    return text.substring(cut);
  }
}
