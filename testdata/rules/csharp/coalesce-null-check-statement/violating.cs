using System;

public class Loader
{
    public string Name(object source)
    {
        var item = source as string;
        if (item == null)
            throw new InvalidOperationException();
        return item;
    }

    public string Fallback(string input)
    {
        string text = Normalize(input);
        if (text is null)
        {
            text = "none";
        }
        return text;
    }

    private string Normalize(string value) => value;
}
