using System;

public class Checks
{
    public void Run(string value)
    {
        throw new ArgumentNullException("value must not be null");
    }

    public void Other(string value)
    {
        throw new ArgumentException("value", "the value is wrong");
    }
}
