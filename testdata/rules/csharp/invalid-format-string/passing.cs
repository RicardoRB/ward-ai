using System;
using System.IO;
using System.Text;

class Report
{
    void Write(int count, string name, TextWriter writer, StringBuilder builder, string dynamic)
    {
        var a = string.Format("{0} of {1}", count, name);
        var b = string.Format("{{literal}} {0,-8:N2}", count);
        Console.WriteLine("total {0:{x}}", count);
        Console.WriteLine("{");
        Console.WriteLine("a { b");
        writer.WriteLine("{0}", name);
        builder.AppendFormat("{0,5}", count);
        var c = string.Format(dynamic, count);
        var d = count.ToString("{0");
        var e = string.Format(null, "{0:N2} {1}", count, name);
        var f = string.Format(System.Globalization.CultureInfo.InvariantCulture, "{0}", count);
    }

    string Format(string template, int value) => template;

    string Use() => Format("{", 1);
}
