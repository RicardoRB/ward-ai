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

    public int Keyed(System.Collections.Generic.IEnumerable<int> seen)
    {
        var byValue = new List<int>(seen).ToDictionary(x => x);
        var first = new List<System.Collections.Generic.Dictionary<int, int>>(Make())[0];
        return byValue[byValue.Count - 1] + first[first.Count - 1];
    }

    // var a = items[items.Length - 1];
    private string text = "var a = items[items.Length - 1];";
}
