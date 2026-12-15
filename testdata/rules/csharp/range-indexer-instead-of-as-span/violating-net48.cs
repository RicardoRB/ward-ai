using System;

public class Slices
{
    public int Run(string text, string other)
    {
        ReadOnlySpan<char> a = text[1..3];
        var ok = int.TryParse(other.Substring(1), out var number);
        return a.Length + number;
    }
}
