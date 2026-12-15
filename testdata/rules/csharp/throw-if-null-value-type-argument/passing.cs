using System;

public class Guard
{
    public void Run(string text, object value, int[] numbers, Action action)
    {
        ArgumentNullException.ThrowIfNull(text);
        ArgumentNullException.ThrowIfNull(value);
        ArgumentNullException.ThrowIfNull(numbers);
        ArgumentNullException.ThrowIfNull(action, nameof(action));
        Check.ThrowIfNull(5);
    }
}

public static class Check
{
    public static void ThrowIfNull(int value)
    {
    }
}
