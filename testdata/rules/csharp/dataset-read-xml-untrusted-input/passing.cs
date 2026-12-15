using System.Data;
using System.IO;
using System.Xml;
using Microsoft.AspNetCore.Mvc;

public class ImportController : ControllerBase
{
    public void Fixed()
    {
        var set = new DataSet();
        set.ReadXml("catalog.xml");
    }

    public void Local(string path)
    {
        var table = new DataTable();
        table.ReadXml(path);
    }

    public void Counted()
    {
        var count = int.Parse(Request.Query["count"]);
        var set = new DataSet();
        set.ReadXml("catalog-" + count + ".xml");
    }

    public void Other()
    {
        var reader = new StreamReader(Request.Body);
        var text = reader.ReadToEnd();
        var document = new XmlDocument();
        document.LoadXml(text);
    }

    public void NotData(Reporter reporter)
    {
        reporter.ReadXml(Request.Body);
    }
}

public class Reporter
{
    public void ReadXml(Stream input)
    {
    }
}
