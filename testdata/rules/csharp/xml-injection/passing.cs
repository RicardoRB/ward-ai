using System.Xml;
using Microsoft.AspNetCore.Mvc;

public class DocController : ControllerBase
{
    public void Build(XmlWriter writer)
    {
        var note = Request.Form["note"];
        writer.WriteString(note);
        writer.WriteRaw("<fixed/>");
    }

    public void Fill(XmlElement root)
    {
        var body = Request.Form["body"];
        root.InnerText = body;
        root.InnerXml = "<fixed/>";
    }
}
