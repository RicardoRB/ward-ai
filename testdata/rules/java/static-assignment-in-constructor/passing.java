class Passing {
  private static int created;
  static final String KIND = "plain";
  private int id;
  private String last;

  Passing(String last, int created) {
    this.last = last;
    created = 4;
    this.id = created;
  }

  Passing() {
    int total = 0;
    total++;
    id = total;
  }

  static void reset() {
    created = 0;
  }

  void rename(String name) {
    last = name;
    created++;
  }

  // created++;
  String note = "created++; Passing.created = 1;";
}
