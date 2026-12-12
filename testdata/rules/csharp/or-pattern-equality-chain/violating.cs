public class Checks
{
    public bool Run(int a, string s)
    {
        var x = a == 1 || a == 2;
        var y = s != "a" && s != "b";
        return x || y;
    }
}
