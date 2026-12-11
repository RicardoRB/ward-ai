package shop;

public class Runner {
    public void runRemembered() throws Exception {
        Runtime.getRuntime().exec(Holder.command);
    }

    public void runFixed() throws Exception {
        Runtime.getRuntime().exec(Fixed.command);
    }
}
