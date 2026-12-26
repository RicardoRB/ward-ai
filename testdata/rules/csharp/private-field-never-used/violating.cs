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

public struct Plain
{
    private long _element;
}

[InlineArray(4)]
public struct Buffer
{
    private int _first;
    private static int leftover;
}

[System.Serializable]
public struct Tagged
{
    private int unusedValue;
}
