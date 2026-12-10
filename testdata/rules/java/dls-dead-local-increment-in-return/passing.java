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
