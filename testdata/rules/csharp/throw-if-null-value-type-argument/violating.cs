using System;

public struct Point
{
    public int X;
}

public class Guard
{
    public void Run(int count, Point point, DateTime? when)
    {
        ArgumentNullException.ThrowIfNull(count);
        ArgumentNullException.ThrowIfNull(point, nameof(point));
        ArgumentNullException.ThrowIfNull(when);
    }
}
