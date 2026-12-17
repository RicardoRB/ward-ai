using System;

public static class Startup
{
    [Obsolete("x")]
    public static void Init() { }

    // [ModuleInitializer]
    private static string text = "[ModuleInitializer]";
}
