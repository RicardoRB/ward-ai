public class Counter
{
    private int unused;
    private readonly string label = "x", other = "y";
    static int total;

    public int Value { get; set; }

    public string Label => label;

    private class Nested
    {
        private bool flag;
    }
}
