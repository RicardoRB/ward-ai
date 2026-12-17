using System;

public class Guards
{
    public void Run(int count, int size, int step)
    {
        if (count < 0)
            throw new ArgumentOutOfRangeException(nameof(count));

        if (size <= 0)
        {
            throw new ArgumentOutOfRangeException(nameof(size), "positive");
        }

        if (step == 0)
            throw new ArgumentOutOfRangeException(nameof(step));
    }
}
