using System.IO;
using System.Xml.Schema;

public class SchemaFiles
{
    public XmlSchema FromStream(Stream input, ValidationEventHandler onProblem)
    {
        return XmlSchema.Read(input, onProblem);
    }

    public XmlSchema FromText(TextReader input, ValidationEventHandler onProblem)
    {
        return XmlSchema.Read(input, onProblem);
    }

    public XmlSchema FromFile(string path, ValidationEventHandler onProblem)
    {
        using var file = new FileStream(path, FileMode.Open);
        using var text = new StreamReader(path);
        XmlSchema.Read(text, onProblem);
        return XmlSchema.Read(file, onProblem);
    }
}
