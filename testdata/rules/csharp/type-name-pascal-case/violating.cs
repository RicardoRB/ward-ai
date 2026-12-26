public class widget
{
    public void run()
    {
    }
}

public class Holder
{
    void foo()
    {
    }
}

public static class Native
{
    private static uint getuid()
    {
        return 0;
    }
}

public static partial class Sources
{
    internal static partial void flush();

    [Description("LibraryImport(x)")]
    internal static partial void reset();
}
