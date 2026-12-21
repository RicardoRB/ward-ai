public class Counter
{
    private int used;
    private int written;
    private int shown;
    public const int Exposed = 1;
    protected const int Inherited = 2;
    internal const int SameAssembly = 3;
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

[InlineArray(32)]
public struct Padding
{
    private long _element;
}

[System.Runtime.CompilerServices.InlineArray(4)]
public struct Quad
{
    private int _quadFirst;
}

[InlineArrayAttribute(8)]
public struct Octet
{
    private byte _octetFirst;
}

public class Messages
{
    private int rawCount;
    private string verbatimRoot;
    private int plainCount;

    public string Raw() => $"""total {rawCount}""";

    public string Verbatim() => @$"path {verbatimRoot}\x";

    public string Plain() => $"count {plainCount}";
}
