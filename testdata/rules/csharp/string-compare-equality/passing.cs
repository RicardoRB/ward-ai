public class Compares
{
    public bool Check(string a, string b)
    {
        var x = string.Equals(a, b);
        var y = string.Compare(a, b) < 0;
        var z = string.Compare(a, b) == 1;
        return x || y || z;
    }

    // var x = string.Compare(a, b) == 0;
    private string text = "var x = string.Compare(a, b) == 0;";
}
