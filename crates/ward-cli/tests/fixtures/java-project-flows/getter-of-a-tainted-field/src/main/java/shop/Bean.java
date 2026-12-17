package shop;

import javax.servlet.http.HttpServletRequest;

public class Bean {
    private String command;
    private String label = "ls";
    private Bean next;

    public void load(HttpServletRequest request) {
        this.command = request.getParameter("cmd");
    }

    public void loadNext(HttpServletRequest request) {
        this.next.label = request.getParameter("label");
    }

    public String getCommand() {
        return command;
    }

    public String getLabel() {
        return label;
    }

    public String getNextCommand() {
        return this.next.command;
    }
}
