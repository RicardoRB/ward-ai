using System;

public static class Scanner
{
    private static readonly char[] Letters = new[] { 'a', 'b', 'c', 'x', 'y', 'z' };
    private static readonly char[] Braces = { '(', ')', '[', ']', '{', '}' };

    public static int First(ReadOnlySpan<char> text) => text.IndexOfAny(Letters);

    public static bool OnlyMine(ReadOnlySpan<char> text) => !text.ContainsAnyExcept("abcxyz");

    public static int Last(Span<char> text) => text.LastIndexOfAny(new[] { 'a', 'b', 'c', 'd', 'e', 'f' });

    public static int Brace(ReadOnlySpan<char> text) => text.IndexOfAny(Braces);

    public static int FromString(string text) => text.AsSpan().IndexOfAnyExcept(new char[] { '0', '1', '2', '3', '4', '5', '6' });
}
