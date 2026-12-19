using System;

public class Checks
{
    public void Run(string value)
    {
        throw new ArgumentNullException(nameof(value));
    }

    public void Other(string value)
    {
        throw new ArgumentException("the value is wrong", nameof(value));
    }

    public void Third(string value)
    {
        throw new ArgumentNullException(nameof(value), "must not be null");
    }

    // throw new ArgumentNullException("value must not be null");
    private string text = "throw new ArgumentNullException(\"value must not be null\");";
}
