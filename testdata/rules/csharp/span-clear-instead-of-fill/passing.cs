using System;

public class Worker
{
    public void Run(Span<byte> bytes, Span<int> numbers, Span<bool> flags, byte[] array)
    {
        bytes.Fill(1);
        numbers.Clear();
        flags.Fill(true);
        Array.Fill(array, (byte)0);
    }
}
