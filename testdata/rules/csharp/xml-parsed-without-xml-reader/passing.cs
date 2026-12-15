using System.Data;
using System.IO;
using System.Xml;
using System.Xml.Serialization;
using System.Xml.XPath;

public class Intake
{
    public void FromReader(DataSet set, XmlReader reader)
    {
        set.ReadXml(reader);
        set.ReadXmlSchema(reader);
    }

    public object Open(XmlSerializer serializer, XmlReader reader)
    {
        return serializer.Deserialize(reader);
    }

    public XPathDocument Document(XmlReader reader)
    {
        return new XPathDocument(reader);
    }

    // Methods of other types with the same names are not the library's.
    public void Unrelated(Local local, Stream input)
    {
        local.ReadXml(input);
        local.Deserialize(input);
        var made = new XPathDocument(Unknown.Value);
        Unknown.Reader.ReadXml(input);
    }
}

public class Local
{
    public void ReadXml(Stream input) { }
    public object Deserialize(Stream input) { return null; }
}
