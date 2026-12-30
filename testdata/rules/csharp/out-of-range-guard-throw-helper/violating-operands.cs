using System;

public class Limits
{
    private long total;

    public void Run(double ratio)
    {
        if (ratio < 0)
            throw new ArgumentOutOfRangeException(nameof(ratio));

        if (total < 0)
            throw new ArgumentOutOfRangeException(nameof(total));
    }
}
