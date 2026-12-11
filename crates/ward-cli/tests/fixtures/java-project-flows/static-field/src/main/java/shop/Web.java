package shop;

import javax.servlet.http.HttpServletRequest;

public class Web {
    public void remember(HttpServletRequest request) {
        Holder.command = request.getParameter("cmd");
        Fixed.command = "ls";
    }
}
