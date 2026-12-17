using System;

public class Guards
{
    public void Run(int count, int size)
    {
        ArgumentOutOfRangeException.ThrowIfNegative(count);

        if (count < 1)
            throw new ArgumentOutOfRangeException(nameof(count));

        if (size < 0)
            throw new ArgumentOutOfRangeException(nameof(count));

        if (size < 0)
            throw new ArgumentException("negative", nameof(size));
    }

    // if (count < 0) throw new ArgumentOutOfRangeException(nameof(count));
    private string text = "if (count < 0) throw new ArgumentOutOfRangeException(nameof(count));";
}
