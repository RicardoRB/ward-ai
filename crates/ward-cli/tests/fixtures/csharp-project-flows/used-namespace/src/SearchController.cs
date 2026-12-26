using Microsoft.AspNetCore.Mvc;
using Microsoft.Data.SqlClient;
using App.Data;
namespace App.Web;

public class SearchController : ControllerBase
{
    public IActionResult Search(SqlConnection db)
    {
        string term = Request.Query["term"];
        ProductStore store = new ProductStore();
        store.Find(term, db);
        return Ok();
    }

    public IActionResult Silent(SqlConnection db)
    {
        string term = Request.Query["term"];
        ProductStore store = new ProductStore();
        store.Find("fixed", db);
        store.Find(int.Parse(term).ToString(), db);
        AuditLog log = new AuditLog();
        log.Find(term, db);
        var unknown = Services.Get();
        unknown.Find(term, db);
        return Ok();
    }
}
