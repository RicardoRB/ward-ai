public class A
{
    public int P { get { return 1; } set { } }
    public int Q { get; init; }
    public int R { get; set; }
    public int S { set { } }
    // public int T { set { } get { return 1; } }
    private string text = "{ set { } get { return 1; } }";
}
