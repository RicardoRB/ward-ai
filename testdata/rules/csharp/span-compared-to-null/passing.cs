using System;

public class Worker
{
    public void Run(Span<byte> span, byte[] array, string text)
    {
        if (span.IsEmpty) { }
        if (array == null) { }
        if (text != null) { }
        if (span == Span<byte>.Empty) { }
    }
}
