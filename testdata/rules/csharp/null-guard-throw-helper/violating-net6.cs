using System;

public class Guards
{
    public void Run(string name, object other)
    {
        if (name == null)
            throw new ArgumentNullException(nameof(name));

        if (other == null)
        {
            throw new ArgumentNullException(nameof(other));
        }
    }
}
