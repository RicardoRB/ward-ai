public class Settings
{
    public static readonly int Count = 1;
    public const string Name = "x";
    private static int hidden;
    public int Instance { get; set; }
}

public static class R
{
    private static class E
    {
        public static object Instance = new();
    }

    internal static class F
    {
        public static int Count;
    }
}

internal class Hidden
{
    public static int Count;
}

// public static int Count;
public class Ward1032
{
    public const string InAString = "public static int Count;";
}
