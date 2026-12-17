using System;

public static class Scanner
{
    public static bool OnlyMine(ReadOnlySpan<char> text) => !text.ContainsAnyExcept("abcxyz");
}
