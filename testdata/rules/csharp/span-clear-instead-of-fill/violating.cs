using System;

public class Worker
{
    public void Run(Span<byte> bytes, Span<int> numbers)
    {
        bytes.Fill(0);
        numbers.Fill(default);
    }
}
