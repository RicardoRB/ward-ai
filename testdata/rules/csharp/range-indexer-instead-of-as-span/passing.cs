using System;
using System.Collections.Generic;

public class Slices
{
    private static int Count(ReadOnlySpan<char> text) => text.Length;
    private static int Length(string text) => text.Length;
    private static int Sum(int[] numbers) => numbers.Length;

    public int Run(string text, int[] numbers, List<int> list)
    {
        var a = text[1..3];
        string b = text[1..];
        int[] c = numbers[1..];
        ReadOnlySpan<char> d = text.AsSpan()[1..3];
        ReadOnlySpan<char> e = (ReadOnlySpan<char>)text[1..3];
        ReadOnlySpan<int> f = numbers.AsSpan(1);
        ReadOnlySpan<char> g = text.AsSpan(1, 2);
        var h = Length(text[1..]);
        var i = Sum(numbers[1..]);
        var j = Count(text.AsSpan(1));
        var k = list[1..];
        var l = text[1];
        ReadOnlySpan<char> m = text[1..3].AsSpan();
        var n = int.Parse(text.Substring(1), System.Globalization.NumberStyles.Integer);
        var o = int.TryParse(text.AsSpan(1), out var parsed);
        var p = decimal.Parse(text.Substring(1));
        var q = int.Parse(text.Trim());
        return n + (int)p + q + (o ? parsed : 0) + a.Length + b.Length + c.Length + d.Length + e.Length + f.Length + g.Length + h + i + j + k.Count + l + m.Length;
    }
}
