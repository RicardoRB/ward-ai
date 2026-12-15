using System.IO;
using System.Xml;

public class Loader
{
    public void Load(Stream stream, string text)
    {
        var first = new XmlValidatingReader(stream, XmlNodeType.Element, null);
        var second = new XmlValidatingReader(text, XmlNodeType.Element, null);
    }
}
