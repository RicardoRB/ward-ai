using System;

public class Worker
{
    public void Run(Span<byte> span, ReadOnlySpan<char> text)
    {
        if (span == null) { }
        if (text != null) { }
        if (span == default) { }
    }
}
