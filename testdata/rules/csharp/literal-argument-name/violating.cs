using System;

public class Checks
{
    public void Run(string name, int count)
    {
        if (name == null)
        {
            throw new ArgumentNullException("name");
        }

        if (count < 0)
        {
            throw new ArgumentOutOfRangeException("count");
        }

        if (count == 0)
        {
            throw new ArgumentException("must not be zero", "count");
        }
    }
}
