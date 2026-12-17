public class Plain
{
    public static int Count() { return 0; }
}

public class Cache<T>
{
    public int Size() { return 0; }

    private static int hidden;

    internal static int Internal() { return 1; }

    // public static int Count() { return 0; }
    private string text = "public static int Count() { return 0; }";
}
