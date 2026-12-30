import java.text.SimpleDateFormat;
class Dates {
  private static final String NAME = "yyyy";
  private SimpleDateFormat format;
  private static final FastDateFormat FAST = FastDateFormat.getInstance(NAME);
  static final SafeDecimalFormat SAFE = new SafeDecimalFormat();
}

final class QuotedJavaUnsynchronizedStaticFormatter {
  // private static final SimpleDateFormat FORMAT = new SimpleDateFormat("yyyy");
  private String quoted = "private static final SimpleDateFormat FORMAT = new SimpleDateFormat(\"yyyy\");";
}

final class Locked {
  private static final java.text.SimpleDateFormat FORMAT = new java.text.SimpleDateFormat("yyyy");

  String year(java.util.Date date) {
    synchronized (FORMAT) {
      return FORMAT.format(date);
    }
  }

  java.util.Date parse(String text) throws java.text.ParseException {
    synchronized (Locked.FORMAT) {
      return Locked.FORMAT.parse(text);
    }
  }
}

final class ClassLocked {
  private static final java.text.DecimalFormat NUMBER = new java.text.DecimalFormat("0");

  static synchronized String write(int value) {
    return NUMBER.format(value);
  }
}
