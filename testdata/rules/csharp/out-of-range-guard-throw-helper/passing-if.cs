using System;

public class Sample
{
    public void Run(int count)
    {
#if NET8_0_OR_GREATER
        System.Console.WriteLine();
#else
        if (count < 0) throw new ArgumentOutOfRangeException(nameof(count));
#endif
    }
}
