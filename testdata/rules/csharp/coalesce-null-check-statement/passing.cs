using System;

public class Loader
{
    public string Name(object source)
    {
        var item = source as string ?? throw new InvalidOperationException();
        return item;
    }

    public string Other(string input)
    {
        string text = Normalize(input);
        if (text == null)
        {
            text = "none";
            Console.WriteLine(text);
        }
        return text;
    }

    public string Different(string input, string other)
    {
        string text = Normalize(input);
        if (text == null)
        {
            other = "none";
        }
        return text + other;
    }

    public string WithElse(string input)
    {
        string text = Normalize(input);
        if (text == null)
        {
            text = "a";
        }
        else
        {
            text = "b";
        }
        return text;
    }

    public string NotNull(string input)
    {
        string text = Normalize(input);
        if (text != null)
        {
            text = "set";
        }
        return text;
    }

    public string NotAdjacent(string input)
    {
        string text = Normalize(input);
        Console.WriteLine(input);
        if (text == null)
        {
            text = "none";
        }
        return text;
    }

    private string Normalize(string value) => value;
}
