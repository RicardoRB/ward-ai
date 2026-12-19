using System;

public class Checks
{
    public void Run(string name, int count)
    {
        if (name == null)
        {
            throw new ArgumentNullException(nameof(name));
        }

        if (count < 0)
        {
            throw new ArgumentOutOfRangeException(nameof(count), count, "negative");
        }

        throw new ArgumentException("must not be zero", nameof(count));
    }

    // throw new ArgumentNullException("name");
    private string text = "throw new ArgumentNullException(\"name\");";
}
