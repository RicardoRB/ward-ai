using System.Globalization;
using System.Text;

public sealed class Messages
{
    private static readonly CompositeFormat Cached = CompositeFormat.Parse("Hello {0}, you have {1} messages");

    private static readonly string Plain = "no placeholders here";

    private static string Fresh() => "{0}";

    private const string Fixed = "{0}!";

    private readonly string instanceFormat = "{0}?";

    public string Greeting(string name, int count) => string.Format(CultureInfo.InvariantCulture, Cached, name, count);

    public string Direct(string name) => string.Format("{0} {1}", name, 1);

    public string Constant(string name) => string.Format(Fixed, name);

    public string Instance(string name) => string.Format(instanceFormat, name);

    public string Computed(string name) => string.Format(Fresh(), name);

    public string Local(string name)
    {
        string format = "{0}.";
        return string.Format(format, name);
    }

    public void Append(StringBuilder builder, string name)
    {
        builder.AppendFormat(CultureInfo.InvariantCulture, Cached, name, 1);
        builder.Append(Plain);
    }
}
