using System;

public class Buffers
{
    public byte[] Empty() => Array.Empty<byte>();

    public int[] Few() => new int[2];

    public int[] Filled() => new[] { 1, 2 };

    public int[] Sized(int n) => new int[n];

    // new byte[0]
    public string Text() => "new byte[0]";
}
