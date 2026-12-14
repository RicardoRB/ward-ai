public class Counter
{
    private int used;
    private int written;
    private int shown;
    public int exposed;
    protected int inherited;
    internal int sameAssembly;
    private const int Limit = 3;
    [System.Obsolete]
    private int tagged;

    public int Next() => ++used;

    public void Set() { this.written = 1; }

    public string Show() => $"value {shown}";
}

public partial class Split
{
    private int parts;
}

public class Outer
{
    private int shared;

    private class Nested
    {
        public int Read(Outer o) => o.shared;
    }
}
