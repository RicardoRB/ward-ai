public class A
{
    private const string Text = "public int hidden;";
    public int Count;
    public readonly int Other = 1;
    public const int Limit = 1;
    private readonly int count = 1;
    readonly int plain = 2;
    // public int hidden;

    public int Sum() => count + plain;
}
