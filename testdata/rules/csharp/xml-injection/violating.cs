using System.Xml;
using Microsoft.AspNetCore.Mvc;

public class DocController : ControllerBase
{
    public void Build(XmlWriter writer)
    {
        var note = Request.Form["note"];
        writer.WriteRaw(note);
    }

    public void Fill(XmlElement root)
    {
        var body = Request.Form["body"];
        root.InnerXml = body;
    }
}
