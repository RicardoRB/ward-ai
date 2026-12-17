public class Shapes
{
    public void Run(int a, int b)
    {
        var anon = new { a, Size = 2 };
        var tuple = (a, b);
        var named = (first: a, second: b);
        var other = new { Total = a + b, Value = b };
    }

    // var anon = new { a = a };
    private string text = "var anon = new { a = a };";
}
