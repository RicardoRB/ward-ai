using System;

public class Guards
{
    public void Run(string name, object other)
    {
        ArgumentNullException.ThrowIfNull(name);

        if (other == null)
        {
            throw new ArgumentNullException(nameof(name));
        }

        if (other == null)
        {
            Log();
            throw new ArgumentNullException(nameof(other));
        }
    }

    private void Log() { }

    // if (name == null) throw new ArgumentNullException(nameof(name));
    private string text = "if (name == null) throw new ArgumentNullException(nameof(name));";
}
