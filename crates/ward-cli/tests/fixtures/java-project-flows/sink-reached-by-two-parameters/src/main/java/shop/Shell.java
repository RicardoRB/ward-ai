package shop;

public class Shell {
    public static void run(String program, String flags) throws Exception {
        String line = program + " " + flags;
        Runtime.getRuntime().exec(line);
    }
}
