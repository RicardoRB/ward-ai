using System.DirectoryServices;
using Microsoft.AspNetCore.Mvc;

public class SampleController : ControllerBase
{
    public SearchResultCollection Find()
    {
        var user = Request.Query["user"];
        var searcher = new DirectorySearcher("(uid=" + user + ")");
        return searcher.FindAll();
    }

    public SearchResult Lookup(DirectorySearcher searcher)
    {
        var user = Request.Query["user"];
        searcher.Filter = $"(&(objectClass=person)(cn={user}))";
        return searcher.FindOne();
    }

    public DirectoryEntry Bind()
    {
        var path = Request.Query["path"];
        return new DirectoryEntry(path);
    }
}
