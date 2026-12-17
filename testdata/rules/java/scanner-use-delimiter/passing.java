import java.io.InputStream;
import java.util.Scanner;

class Reads {
    String comma(InputStream in) {
        Scanner scanner = new Scanner(in).useDelimiter(",");
        return scanner.next();
    }

    String text() {
        // new Scanner(in).useDelimiter("\\A")
        return "new Scanner(in).useDelimiter(\"\\\\A\")";
    }
}
