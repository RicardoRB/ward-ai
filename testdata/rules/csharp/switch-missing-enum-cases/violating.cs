namespace Shop;

public enum Color { Red, Green, Blue }

public class Palette
{
    private Color current;

    public int Weight(Color color)
    {
        switch (color)
        {
            case Color.Red:
                return 1;
            case Color.Green:
                return 2;
        }
        return 0;
    }

    public string Name(Color color) => color switch
    {
        Color.Red => "red",
        Color.Green or Color.Blue when current == Color.Red => "other",
    };

    public int Field()
    {
        switch (current)
        {
            case Shop.Color.Blue:
                return 3;
        }
        return 0;
    }

    public int Guarded(Color color)
    {
        switch (color)
        {
            case Color.Red:
                return 1;
            case var other when other == Color.Green:
                return 2;
        }
        return 0;
    }
}
