using Microsoft.AspNetCore.Mvc;
using Microsoft.Data.SqlClient;
namespace App.Web;

public class SearchController : ControllerBase
{
    public IActionResult Bare(SqlConnection db)
    {
        Lookup(Request.Query["term"], db);
        return Ok();
    }

    public IActionResult Known(SqlConnection db)
    {
        ProductStore store = new ProductStore();
        store.Lookup(Request.Query["term"], db);
        return Ok();
    }

    public IActionResult Silent(SqlConnection db)
    {
        AuditLog log = new AuditLog();
        log.Lookup(Request.Query["term"], db);
        var unknown = Services.Get();
        unknown.Lookup(Request.Query["term"], db);
        return Ok();
    }

    private void Lookup(string text, SqlConnection db)
    {
        var command = new SqlCommand("SELECT * FROM p WHERE n = '" + text + "'", db);
        command.ExecuteReader();
    }
}

public class ProductStore
{
    public void Lookup(string text, SqlConnection db)
    {
        var command = new SqlCommand("SELECT * FROM p WHERE n = '" + text + "'", db);
        command.ExecuteReader();
    }
}

public class AuditLog
{
    public void Lookup(string text, SqlConnection db)
    {
        System.Console.WriteLine(text);
    }
}
