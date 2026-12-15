public class Totals
{
    public int Area(int width, int height, int margin)
    {
        return margin + (width * 2);
    }

    public int Left(int width, int height, int margin)
    {
        return (width * 2) - margin;
    }

    public bool Ready(bool a, bool b, bool c)
    {
        return a || (b && c);
    }

    public bool Other(bool a, bool b, bool c)
    {
        return (a && b) || c;
    }
}
