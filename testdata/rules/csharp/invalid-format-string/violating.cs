using System;
using System.IO;
using System.Text;

class Report
{
    void Write(int count, string name, TextWriter writer, StringBuilder builder)
    {
        var a = string.Format("{0} of {1", count, name);
        var b = String.Format("{count} items", count);
        Console.WriteLine("total {0", count);
        Console.Write("a } b {0}", count);
        writer.WriteLine("{}", name);
        builder.AppendFormat("{0,x}", count);
        var c = string.Format(null, "{0:N2} {", count);
        var d = string.Format(System.Globalization.CultureInfo.InvariantCulture, "{0", count);
    }
}
