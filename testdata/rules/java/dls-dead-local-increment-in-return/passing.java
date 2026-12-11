final class Check {
  private int count;

  int next() {
    return count++;
  }
}

interface Counter {
  int next();
}

final class Factory {
  Counter create() {
    return new Counter() {
      private int count;

      public int next() {
        return count++;
      }
    };
  }
}

final class Text {
  int next(String count) {
    // return count++;
    String note = "int count = 0; return count++;";
    return note.length();
  }
}
