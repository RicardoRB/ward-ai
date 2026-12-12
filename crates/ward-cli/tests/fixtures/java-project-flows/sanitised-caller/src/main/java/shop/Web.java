package shop;

import java.util.Set;
import javax.servlet.http.HttpServletRequest;

public class Web {
    private static final Set<String> ALLOWED = Set.of("ls", "pwd");

    public void handle(HttpServletRequest request) throws Exception {
        String command = request.getParameter("cmd");
        if (!ALLOWED.contains(command)) {
            throw new IllegalArgumentException(command);
        }
        Shell.run(command);
    }
}
