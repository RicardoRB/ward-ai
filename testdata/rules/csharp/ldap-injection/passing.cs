using System.DirectoryServices;
using Microsoft.AspNetCore.Mvc;

public class SampleController : ControllerBase
{
    public SearchResultCollection Find()
    {
        var searcher = new DirectorySearcher("(objectClass=person)");
        return searcher.FindAll();
    }

    public SearchResult Lookup(DirectorySearcher searcher)
    {
        var id = int.Parse(Request.Query["id"]);
        searcher.Filter = "(employeeNumber=" + id + ")";
        return searcher.FindOne();
    }

    public string Show()
    {
        var user = Request.Query["user"];
        // new DirectorySearcher("(uid=" + user + ")")
        return "searcher.Filter = (uid=" + user + ")";
    }
}
