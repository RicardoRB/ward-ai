using System;

namespace Shop;

public enum Color { Red, Green, Blue }

[Flags]
public enum Style { None = 0, Bold = 1, Italic = 2 }

public enum Alone { Only }

public class Palette
{
    private Color current;

    public int All(Color color)
    {
        switch (color)
        {
            case Color.Red:
                return 1;
            case Color.Green:
            case Color.Blue:
                return 2;
        }
        return 0;
    }

    public int WithDefault(Color color)
    {
        switch (color)
        {
            case Color.Red:
                return 1;
            default:
                return 2;
        }
    }

    public string Arms(Color color) => color switch
    {
        Color.Red => "red",
        Color.Green or Color.Blue => "other",
    };

    public string Discard(Color color) => color switch
    {
        Color.Red => "red",
        _ => "other",
    };

    public int Bits(Style style)
    {
        switch (style)
        {
            case Style.Bold:
                return 1;
        }
        return 0;
    }

    public int Number(int value)
    {
        switch (value)
        {
            case 1:
                return 1;
        }
        return 0;
    }

    public int Variable(Color color)
    {
        switch (color)
        {
            case Color.Red:
                return 1;
            case var other:
                return 2;
        }
        return 0;
    }

    public int Empty(Alone alone)
    {
        switch (alone)
        {
        }
        return 0;
    }
}
