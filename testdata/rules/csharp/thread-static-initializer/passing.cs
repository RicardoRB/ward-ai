using System;

public class Context
{
    [ThreadStatic]
    private static int counter;

    private static int shared = 5;

    [Obsolete]
    private static int old = 1;

    // [ThreadStatic] private static int counter = 5;
    private const string Text = "[ThreadStatic] private static int counter = 5;";
}
