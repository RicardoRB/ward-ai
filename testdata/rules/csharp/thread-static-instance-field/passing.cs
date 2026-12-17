using System;

public class Context
{
    [ThreadStatic]
    private static int counter;

    private int plain;

    [Obsolete]
    private int old;

    // [ThreadStatic] private int counter;
    private const string Text = "[ThreadStatic] private int counter;";
}
