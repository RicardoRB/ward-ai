using System;

public class Guards
{
    public void Run(string name, string other)
    {
        ArgumentException.ThrowIfNullOrEmpty(name);

        if (string.IsNullOrEmpty(other))
        {
            Log();
            throw new ArgumentException("empty", nameof(other));
        }

        if (string.IsNullOrEmpty(name))
        {
            throw new ArgumentException("empty", nameof(other));
        }
    }

    private void Log() { }

    // if (string.IsNullOrEmpty(name)) throw new ArgumentException("empty", nameof(name));
    private string text = "if (string.IsNullOrEmpty(name)) throw new ArgumentException(\"empty\", nameof(name));";
}
