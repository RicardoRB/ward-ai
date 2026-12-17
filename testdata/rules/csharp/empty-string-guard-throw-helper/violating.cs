using System;

public class Guards
{
    public void Run(string name, string other)
    {
        if (string.IsNullOrEmpty(name))
            throw new ArgumentException("empty", nameof(name));

        if (string.IsNullOrEmpty(other))
        {
            throw new ArgumentNullException(nameof(other));
        }
    }
}
