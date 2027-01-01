class Violating {
  Object a = ZoneId.of("Europe/Nowhere");
}

class UtTypo {
  Object zone = java.time.ZoneId.of("UTT");
}
