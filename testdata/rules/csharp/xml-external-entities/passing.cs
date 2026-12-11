using System.Xml;

public class Reader
{
    public XmlReader Open(System.IO.Stream input)
    {
        var settings = new XmlReaderSettings { DtdProcessing = DtdProcessing.Prohibit, XmlResolver = null };
        return XmlReader.Create(input, settings);
    }

    public string Describe()
    {
        // DtdProcessing.Parse new XmlUrlResolver()
        return "DtdProcessing.Parse new XmlUrlResolver()";
    }
}
