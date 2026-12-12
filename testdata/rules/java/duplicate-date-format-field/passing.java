import java.text.SimpleDateFormat;
import java.time.format.DateTimeFormatter;

class T {
    Object a = new SimpleDateFormat("yyyy-MM-dd HH:mm:ss.SSS");
    Object b = DateTimeFormatter.ofPattern("dd/MM/yyyy");
    Object c = new SimpleDateFormat("MM/dd/yyyy hh:mm a");
    Object d = new SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss'Z'");
    Object e = new SimpleDateFormat(pattern);
    Object f = other.ofPattern("dd dd");
    // new SimpleDateFormat("yyyy yyyy")
    String s = "new SimpleDateFormat(\"yyyy yyyy\")";
}
