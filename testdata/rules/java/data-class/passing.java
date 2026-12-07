class Calculator {
  private int total;

  public int add(int value) {
    return total + value;
  }

  public int subtract(int value) {
    return total - value;
  }

  public int reset() {
    total = 0;
    return total;
  }
}

class Row {
  public String a;
  public String b;
  public String c;
  public String d;

  static Row of(String value) {
    final Row row = new Row();
    row.a = value;
    return row;
  }
}

class BusyBase {
  private String name;
  private int count;
  private String mode;
  private String path;

  String getName() {
    return name;
  }

  void setName(String value) {
    name = value;
  }

  String getMode() {
    return mode;
  }

  void setMode(String value) {
    mode = value;
  }

  String render() {
    return name + count;
  }

  String describe() {
    return mode + path;
  }

  int next() {
    count++;
    return count;
  }
}
