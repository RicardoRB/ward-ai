using System.Xml;

public class ClosedDocument : XmlDocument
{
    public ClosedDocument()
    {
        XmlResolver = null;
    }

    public ClosedDocument(string name) : this()
    {
    }
}

public class SafeReader : XmlTextReader
{
    public SafeReader(string path) : base(path)
    {
        this.DtdProcessing = DtdProcessing.Prohibit;
    }
}

public class GuardedDocument : XmlDocument
{
    public GuardedDocument()
    {
        XmlResolver = new XmlSecureResolver(new XmlUrlResolver(), "https://example.test");
    }
}

public class Delegating : XmlDocument
{
    public Delegating()
    {
        Lock();
    }

    private void Lock()
    {
        XmlResolver = null;
    }
}

public partial class Split : XmlDocument
{
}

public class NotXml
{
}

public class Elsewhere : Missing.Base
{
}
