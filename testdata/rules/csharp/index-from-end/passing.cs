public class Ends
{
    public int Last(int[] items, int[] other)
    {
        var a = items[^1];
        var b = items[other.Length - 1];
        var c = items[items.Length];
        var d = items[items.Length + 1];
        return a + b + c + d;
    }

    // var a = items[items.Length - 1];
    private string text = "var a = items[items.Length - 1];";
}
