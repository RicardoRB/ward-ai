using System.Data;
using System.IO;
using Microsoft.AspNetCore.Mvc;

public class ImportController : ControllerBase
{
    public void Body()
    {
        var set = new DataSet();
        set.ReadXml(Request.Body);
    }

    public void Text()
    {
        DataTable table = new DataTable();
        table.ReadXml(new StringReader(Request.Form["xml"]));
    }

    public void Relay()
    {
        var xml = Request.Query["xml"];
        Load(new DataSet(), xml);
    }

    private void Load(DataSet target, string path)
    {
        target.ReadXml(path);
    }
}
