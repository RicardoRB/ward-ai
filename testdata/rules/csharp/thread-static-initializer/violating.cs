using System;

public class Context
{
    [ThreadStatic]
    private static int counter = 5;

    [ThreadStatic] public static string Name = "main", Other;
}
