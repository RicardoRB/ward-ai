using System;
using System.Collections.Generic;

public class Greeter
{
    public int Checked(string text)
    {
        if (text == null)
        {
            throw new ArgumentNullException(nameof(text));
        }
        return text.Length;
    }

    public int Guarded(string text)
    {
        ArgumentNullException.ThrowIfNull(text);
        return text.Length;
    }

    public int Coalesced(string text)
    {
        var value = text ?? throw new ArgumentNullException(nameof(text));
        return value.Length;
    }

    public int? Conditional(string text)
    {
        return text?.Length;
    }

    public int PatternChecked(string text)
    {
        if (text is null)
        {
            return 0;
        }
        return text.Length;
    }

    public int Forwarded(string text)
    {
        Validate(text);
        return text.Length;
    }

    public int Reassigned(string text)
    {
        text = text ?? "";
        return text.Length;
    }

    public int Number(int value)
    {
        return value.GetHashCode();
    }

    public int Captured(string text)
    {
        Func<int> read = () => text.Length;
        return 0;
    }

    private int Private(string text)
    {
        return text.Length;
    }

    internal int Internal(string text)
    {
        return text.Length;
    }

    public int Abstracted(string text, int index)
    {
        return index;
    }

    private static void Validate(string text)
    {
    }
}

internal class Hidden
{
    public int Length(string text)
    {
        return text.Length;
    }
}
