using System;
using System.Buffers;

public static class Scanner
{
    private static readonly SearchValues<char> Cached = SearchValues.Create("abcxyz");
    private static readonly char[] Few = { 'a', 'b', 'c', 'd', 'e' };
    private static readonly char[] Computed = { 'a', 'b', 'c', 'd', 'e', Separator };
    private static char[] Loose = { 'a', 'b', 'c', 'd', 'e', 'f' };
    private const char Separator = ';';

    // A cached set, and a set of five or fewer values.
    public static int First(ReadOnlySpan<char> text) => text.IndexOfAny(Cached);

    public static int Small(ReadOnlySpan<char> text) => text.IndexOfAny(Few);

    public static int FiveInPlace(ReadOnlySpan<char> text) => text.IndexOfAny('a', 'b', 'c', 'd', 'e');

    public static bool FiveLiteral(ReadOnlySpan<char> text) => text.ContainsAny("abcde");

    // A set that is not constant, or a field that can change.
    public static int NotConstant(ReadOnlySpan<char> text, char extra) => text.IndexOfAny(new[] { 'a', 'b', 'c', 'd', 'e', extra });

    public static int Computing(ReadOnlySpan<char> text) => text.IndexOfAny(Computed);

    public static int Reassignable(ReadOnlySpan<char> text) => text.IndexOfAny(Loose);

    public static int Parameter(ReadOnlySpan<char> text, char[] values) => text.IndexOfAny(values);

    // The string method has no overload for a cached set.
    public static int OnString(string text) => text.IndexOfAny(new[] { 'a', 'b', 'c', 'd', 'e', 'f' });

    // A method of the project with the same name.
    public static int Own(Finder finder) => finder.IndexOfAny("abcdefgh");
}

public class Finder
{
    public int IndexOfAny(string values) => values.Length;
}
