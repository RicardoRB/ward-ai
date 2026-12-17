package shop;

public class Web {
    public void handle() throws Exception {
        Shell.run("ls");
        Relay.pass("pwd");
    }
}
