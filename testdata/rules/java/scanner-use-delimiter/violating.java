import java.io.InputStream;
import java.util.Scanner;

class Reads {
    String all(InputStream in) {
        Scanner scanner = new Scanner(in).useDelimiter("\\A");
        return scanner.hasNext() ? scanner.next() : "";
    }
}
