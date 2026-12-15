using System;
using System.Text;

public class Report
{
    public string Build(int count, string text, object other, DateTime when, Writer writer)
    {
        var builder = new StringBuilder();
        builder.Append(count);
        builder.Append(count.ToString("D4"));
        builder.Append(text.ToString());
        builder.Append(other.ToString());
        builder.Append(when.ToString());
        writer.Append(count.ToString());
        return builder.ToString();
    }
}

public class Writer
{
    public void Append(string value)
    {
    }
}
