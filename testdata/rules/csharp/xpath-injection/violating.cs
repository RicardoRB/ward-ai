using System.Xml;
using Microsoft.AspNetCore.Mvc;

public class SampleController : ControllerBase
{
    public XmlNodeList Find(XmlDocument document)
    {
        var name = Request.Query["name"];
        return document.SelectNodes("//user[@name='" + name + "']");
    }

    public XmlNode One(XmlDocument document)
    {
        var name = Request.Query["name"];
        return document.SelectSingleNode($"/users/user[@id='{name}']");
    }

    public XmlNode Relay(XmlDocument document)
    {
        var name = Request.Query["name"];
        return Lookup(document, name);
    }

    private XmlNode Lookup(XmlDocument document, string expression)
    {
        return document.SelectSingleNode(expression);
    }
}
