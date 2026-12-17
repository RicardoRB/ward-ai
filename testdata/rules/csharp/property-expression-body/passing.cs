public class Box
{
    private int width;

    public int Width => width;

    public int Auto { get; set; }

    public int Both
    {
        get { return width; }
        set { width = value; }
    }

    public int Logged
    {
        get { Log(); return width; }
    }

    // public int Height { get { return width * 2; } }
    private string text = "public int Height { get { return width * 2; } }";
}
