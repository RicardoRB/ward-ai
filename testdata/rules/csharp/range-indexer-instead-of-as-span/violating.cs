using System;

public class Slices
{
    private static int Count(ReadOnlySpan<char> text) => text.Length;
    private static int Sum(Span<int> numbers) => numbers.Length;

    public int Run(string text, int[] numbers, byte[] bytes)
    {
        ReadOnlySpan<char> a = text[1..3];
        ReadOnlySpan<int> b = numbers[1..];
        Span<byte> c = bytes[..4];
        Memory<byte> d = bytes[2..^1];
        ReadOnlyMemory<int> e = numbers[^2..];
        var f = Count(text[2..]);
        var g = Sum(numbers[1..3]);
        var h = int.Parse(text.Substring(1));
        var i = long.TryParse(text.Substring(2, 3), out var value);
        return a.Length + b.Length + c.Length + d.Length + e.Length + f + g + h + (i ? value : 0);
    }
}
