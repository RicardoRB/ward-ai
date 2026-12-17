using System.Xml;
using Microsoft.AspNetCore.Mvc;

public class SampleController : ControllerBase
{
    public XmlNodeList Find(XmlDocument document)
    {
        return document.SelectNodes("//user[@active='true']");
    }

    public XmlNode One(XmlDocument document)
    {
        var id = int.Parse(Request.Query["id"]);
        return document.SelectSingleNode("/users/user[@id='" + id + "']");
    }

    public string Show()
    {
        var name = Request.Query["name"];
        // document.SelectNodes("//user[@name='" + name + "']")
        return "document.SelectNodes(//user[@name=" + name + "])";
    }
}
