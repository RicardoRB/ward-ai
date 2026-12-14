using System.Collections.Generic;

public class Registry
{
    private static readonly List<string> Names;
    private static int count;

    static Registry()
    {
        Names = new List<string>();
        count = 1;
    }
}

public struct Settings
{
    private static string name;

    static Settings()
    {
        Settings.name = "a";
    }
}
