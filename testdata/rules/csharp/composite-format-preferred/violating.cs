using System.Globalization;
using System.Text;

public sealed class Messages
{
    private static readonly string Template = "Hello {0}, you have {1} messages";

    private static readonly string Line = "{0}: {1}";

    public string Greeting(string name, int count) => string.Format(Template, name, count);

    public string Localized(string name, int count) => string.Format(CultureInfo.InvariantCulture, Template, name, count);

    public void Append(StringBuilder builder, string name)
    {
        builder.AppendFormat(Line, name, 1);
    }

    public sealed class Nested
    {
        public string Inner(string name) => string.Format(Line, name, 2);
    }
}
