package demo;

import java.text.DateFormat;
import java.text.SimpleDateFormat;
import java.time.format.DateTimeFormatter;

final class Dates {
  // static final DateFormat FORMAT
  static final String TEXT = "static final DateFormat FORMAT";

  static final DateTimeFormatter ISO = DateTimeFormatter.ISO_DATE;
  private final DateFormat own = new SimpleDateFormat("yyyy");

  String show(java.util.Date date) {
    DateFormat local = new SimpleDateFormat("yyyy");
    return local.format(date);
  }
}
