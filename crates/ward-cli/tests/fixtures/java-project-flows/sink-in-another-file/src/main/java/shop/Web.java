package shop;

import javax.servlet.http.HttpServletRequest;

public class Web {
    public void handle(HttpServletRequest request) throws Exception {
        Shell.run(request.getParameter("cmd"));
    }

    public void fixed() throws Exception {
        Shell.run("ls");
    }
}
