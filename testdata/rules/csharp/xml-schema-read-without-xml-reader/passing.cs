using System.IO;
using System.Xml;
using System.Xml.Schema;

public class SchemaFiles
{
    public XmlSchema FromReader(XmlReader input, ValidationEventHandler onProblem)
    {
        return XmlSchema.Read(input, onProblem);
    }

    public XmlSchema FromStream(Stream input, ValidationEventHandler onProblem)
    {
        var settings = new XmlReaderSettings { DtdProcessing = DtdProcessing.Prohibit };
        using var reader = XmlReader.Create(input, settings);
        return XmlSchema.Read(reader, onProblem);
    }

    public XmlSchema Unknown(Missing.Source input, ValidationEventHandler onProblem)
    {
        return XmlSchema.Read(input, onProblem);
    }

    public XmlSchema Other(Stream input)
    {
        return Local.Read(input, null);
    }

    private static class Local
    {
        public static XmlSchema Read(Stream input, ValidationEventHandler onProblem) => null;
    }
}
