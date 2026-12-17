using System.Data;
using System.IO;
using System.Xml;
using System.Xml.Serialization;
using System.Xml.XPath;

public class Intake
{
    public void FromStream(DataSet set, Stream input, string path, TextReader text)
    {
        set.ReadXml(input);
        set.ReadXml(path);
        set.ReadXmlSchema(text);
    }

    public object Open(XmlSerializer serializer, Stream input)
    {
        return serializer.Deserialize(input);
    }

    public XPathDocument Document(string path)
    {
        return new XPathDocument(path);
    }
}
