using System;

public class Buffers
{
    public void Run(int n)
    {
        for (int i = 0; i < n; i++)
        {
            Span<int> a = stackalloc int[4];
        }

        while (n > 0)
        {
            var b = stackalloc byte[8];
            n--;
        }
    }
}
