using System;

public class Copier
{
    public void Run(int[] source, int[] target, byte[] raw, long[] wide)
    {
        Buffer.BlockCopy(source, 0, target, 0, source.Length);
        Buffer.BlockCopy(raw, 0, wide, 0, wide.Length);
        System.Buffer.BlockCopy(source, 0, target, 0, target.Length);
    }
}
