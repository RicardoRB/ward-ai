using Microsoft.AspNetCore.Mvc;
using Microsoft.Data.SqlClient;
using Store = App.Data.ProductStore;
using Log = App.Data.AuditLog;
namespace App.Web;

public class SearchController : ControllerBase
{
    public void Static(SqlConnection db)
    {
        string term = Request.Query["term"];
        Store.Query(term, db);
    }

    public void Typed(SqlConnection db)
    {
        string term = Request.Query["term"];
        Store store = new Store();
        store.Find(term, db);
    }

    public void Created(SqlConnection db)
    {
        string term = Request.Query["term"];
        var store = new Store();
        store.Find(term, db);
    }

    public void Global(SqlConnection db)
    {
        string term = Request.Query["term"];
        Everywhere.Query(term, db);
    }

    public void Silent(SqlConnection db)
    {
        string term = Request.Query["term"];
        Store.Query("fixed", db);
        Log.Query(term, db);
        Log log = new Log();
        log.Find(term, db);
    }
}
