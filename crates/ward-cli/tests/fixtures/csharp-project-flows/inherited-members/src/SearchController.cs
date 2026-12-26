using Microsoft.AspNetCore.Mvc;
using Microsoft.Data.SqlClient;
using App.Data;
namespace App.Web;

public class SearchController : SearchBase
{
    public void Bare(SqlConnection db)
    {
        string term = Request.Query["term"];
        Find(term, db);
    }

    public void This(SqlConnection db)
    {
        string term = Request.Query["term"];
        this.Find(term, db);
    }

    public void Base(SqlConnection db)
    {
        string term = Request.Query["term"];
        base.Load(term, db);
    }

    public void Typed(SqlConnection db)
    {
        string term = Request.Query["term"];
        var store = new ProductStore();
        store.Run(term, db);
    }

    public void Silent(SqlConnection db)
    {
        string term = Request.Query["term"];
        Find("fixed", db);
        Load(term, db);
        var quiet = new QuietStore();
        quiet.Run(term, db);
    }

    protected override void Load(string text, SqlConnection db)
    {
    }
}
