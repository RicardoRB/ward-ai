package shop;

import javax.servlet.http.HttpServletRequest;

public class Web {
    public void handle(HttpServletRequest request) throws Exception {
        Shell.run(request.getParameter("program"), request.getParameter("flags"));
    }
}
