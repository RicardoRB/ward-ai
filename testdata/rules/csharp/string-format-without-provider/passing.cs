using System;
using System.Globalization;

public class Report
{
    public string Line(int total)
    {
        var a = string.Format(CultureInfo.InvariantCulture, "{0} items", total);
        var b = string.Join(",", total);
        return b + a;
    }

    // var a = string.Format("{0} items", total);
    private string text = "var a = string.Format(\"{0} items\", total);";
}
