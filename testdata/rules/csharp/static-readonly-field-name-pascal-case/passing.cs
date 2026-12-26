public class A
{
    private const string Text = "private static readonly int hidden = 1;";
    private static readonly int Count = 1;
    private readonly int count = 1;
    private static int total = 1;
    public static int Next() => ++total;
    // private static readonly int hidden = 1;
}
