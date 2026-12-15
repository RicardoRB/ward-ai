using System;

public class Parser
{
    public int Sum(Span<int> values)
    {
        var total = 0;
        foreach (var value in values)
        {
            total += value;
        }
        return total;
    }

    private static byte First(Span<byte> data) => data[0];

    internal bool IsBlank(Span<int> items)
    {
        return items.IsEmpty;
    }

    public byte[] Copy(Span<byte> source) => source.ToArray();

    private int Total(Span<int> values)
    {
        var total = 0;
        for (var i = 0; i < values.Length; i++)
        {
            total += values[i];
        }
        return total;
    }

    public void Move(Span<byte> source, Span<byte> target)
    {
        source.CopyTo(target);
    }
}
