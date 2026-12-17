using System.Xml;

public class Reader
{
    public XmlReader Open(System.IO.Stream input)
    {
        var settings = new XmlReaderSettings { DtdProcessing = DtdProcessing.Parse };
        return XmlReader.Create(input, settings);
    }

    public void Load(XmlDocument document)
    {
        document.XmlResolver = new XmlUrlResolver();
    }
}
