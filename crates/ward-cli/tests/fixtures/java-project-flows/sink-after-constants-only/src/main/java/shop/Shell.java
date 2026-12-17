package shop;

public class Shell {
    public static void run(String command) throws Exception {
        String line = command;
        Runtime.getRuntime().exec(line);
    }
}
