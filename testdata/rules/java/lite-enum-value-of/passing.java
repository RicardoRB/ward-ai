class LiteEnumPassing {
  Color parse(String name, int number, Full full) {
    Color a = Color.forNumber(number);
    Full b = Full.valueOf(name);
    Other c = Other.valueOf(name);
    return a;
  }
}
