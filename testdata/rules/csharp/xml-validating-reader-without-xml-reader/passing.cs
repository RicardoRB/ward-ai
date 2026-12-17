using System.IO;
using System.Xml;

public class Loader
{
    public void Load(XmlReader reader, Mystery unknown)
    {
        var first = new XmlValidatingReader(reader);
        var second = new XmlValidatingReader(unknown, XmlNodeType.Element, null);
        var third = new Wrapper(new MemoryStream());
    }
}

public class Wrapper
{
    public Wrapper(Stream stream) { }
}
