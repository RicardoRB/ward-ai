using System;

public class Report
{
    public string Line(int total)
    {
        var a = string.Format("{0} items", total);
        return String.Format("total {0}", total);
    }
}
