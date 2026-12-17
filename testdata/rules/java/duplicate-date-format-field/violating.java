import java.text.SimpleDateFormat;
import java.time.format.DateTimeFormatter;

class T {
    Object a = new SimpleDateFormat("yyyy-MM-dd HH:mm:ss yyyy");
    Object b = DateTimeFormatter.ofPattern("dd/MM/yyyy dd");
    Object c = new SimpleDateFormat("hh:mm a, hh:mm a", locale);
}
