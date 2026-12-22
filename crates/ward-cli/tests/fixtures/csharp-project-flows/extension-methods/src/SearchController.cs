using Microsoft.AspNetCore.Mvc;
using Microsoft.Data.SqlClient;
using App.Data;
namespace App.Web;

public class SearchController : ControllerBase
{
    public void OnString(SqlConnection db)
    {
        string term = Request.Query["term"];
        term.Search(db);
    }

    public void OnClass(SqlConnection db)
    {
        string term = Request.Query["term"];
        var store = new ProductStore();
        store.Load(term, db);
    }

    public void OnBase(SqlConnection db)
    {
        string term = Request.Query["term"];
        var store = new ProductStore();
        store.Purge(term, db);
    }

    public void Silent(SqlConnection db)
    {
        string term = Request.Query["term"];
        "fixed".Search(db);
        int size = term.Length;
        size.Search(db);
        var unknown = Services.Get();
        unknown.Search(db);
        unknown.Load(term, db);
    }
}
