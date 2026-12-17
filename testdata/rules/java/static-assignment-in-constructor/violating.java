class Violating {
  private static int created;
  static String last;
  private int id;

  Violating(String name) {
    created++;
    Violating.last = name;
    this.id = created;
    created = created + 1;
  }
}
