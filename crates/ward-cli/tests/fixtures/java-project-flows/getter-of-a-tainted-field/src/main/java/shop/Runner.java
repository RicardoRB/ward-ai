package shop;

public class Runner {
    public void runCommand(Bean bean) throws Exception {
        Runtime.getRuntime().exec(bean.getCommand());
    }

    public void runLabel(Bean bean) throws Exception {
        Runtime.getRuntime().exec(bean.getLabel());
    }

    public void runNext(Bean bean) throws Exception {
        Runtime.getRuntime().exec(bean.getNextCommand());
    }
}
