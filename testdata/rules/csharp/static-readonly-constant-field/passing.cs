using System;

public class Limits
{
    public const int Max = 10;
    private static readonly string Computed = string.Concat("a", "b");
    private static readonly object Marker = "marker";
    private static readonly DateTime Start = DateTime.UtcNow;
    private readonly int instance = 5;
    private static int Counter = 1;
    private static readonly string Missing = null;

    // public static readonly int Max = 10;
    private const string Text = "public static readonly int Max = 10;";
}
