using System;

public class Copier
{
    public void Run(int[] source, int[] target, byte[] raw, byte[] other, long[] wide)
    {
        Buffer.BlockCopy(source, 0, target, 0, source.Length * sizeof(int));
        Buffer.BlockCopy(raw, 0, other, 0, raw.Length);
        Buffer.BlockCopy(raw, 0, wide, 0, raw.Length);
        Buffer.BlockCopy(source, 0, target, 0, Math.Min(source.Length, 4));
        Buffer.BlockCopy(source, 0, target, 0, other.Length);
    }
}
