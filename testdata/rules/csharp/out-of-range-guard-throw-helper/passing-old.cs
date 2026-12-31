using System;

public class Sample
{
    public void Run(int count)
    {
        if (count < 0) throw new ArgumentOutOfRangeException(nameof(count));
    }
}
