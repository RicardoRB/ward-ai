public class Totals
{
    public int Area(int width, int height, int margin)
    {
        return margin + width * 2;
    }

    public int Needed(int a, int b, int c)
    {
        return (a + b) * c;
    }

    public int Same(int a, int b, int c)
    {
        return a + (b - c);
    }

    public bool Ready(bool a, bool b, bool c)
    {
        return (a || b) && c;
    }

    public bool Plain(bool a, bool b, bool c)
    {
        return a || b && c;
    }
}
