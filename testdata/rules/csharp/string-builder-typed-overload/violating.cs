using System.Text;

public class Report
{
    public string Build(int count, char mark, double ratio, bool flag)
    {
        var builder = new StringBuilder();
        builder.Append(count.ToString());
        builder.Append(mark.ToString());
        builder.Insert(0, ratio.ToString());
        builder.Append(flag.ToString());
        return builder.ToString();
    }
}
