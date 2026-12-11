package shop;

import javax.servlet.http.HttpServletRequest;

public class Web {
    public void handle(HttpServletRequest request) throws Exception {
        Relay.pass(request.getParameter("cmd"));
    }
}
