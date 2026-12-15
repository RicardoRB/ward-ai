using System.Xml;

public class OpenDocument : XmlDocument
{
}

public class PlainReader : XmlTextReader
{
    public PlainReader(string path) : base(path)
    {
    }
}

public class LooseDocument : XmlDocument
{
    public LooseDocument()
    {
        PreserveWhitespace = true;
    }

    public LooseDocument(string name)
    {
        XmlResolver = new XmlUrlResolver();
    }
}
