public class Checks
{
    public bool Run(int a, int b, string s)
    {
        var x = a is 1 or 2;
        var y = a == 1 || b == 2;
        var z = a == 1 && a == 2;
        var w = a == b || a == 2;
        return x || y || z || w;
    }

    // var x = a == 1 || a == 2;
    private string text = "var x = a == 1 || a == 2;";
}
