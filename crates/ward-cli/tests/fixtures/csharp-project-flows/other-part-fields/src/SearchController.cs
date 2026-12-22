using Microsoft.AspNetCore.Mvc;
using Microsoft.Data.SqlClient;
namespace App.Web;

public partial class SearchController : SearchBase
{
    public void Field(SqlConnection db)
    {
        string term = Request.Query["term"];
        _store.Find(term, db);
    }

    public void This(SqlConnection db)
    {
        string term = Request.Query["term"];
        this._store.Find(term, db);
    }

    public void Property(SqlConnection db)
    {
        string term = Request.Query["term"];
        Products.Find(term, db);
    }

    public void Inherited(SqlConnection db)
    {
        string term = Request.Query["term"];
        inherited.Find(term, db);
    }

    public void Silent(SqlConnection db)
    {
        string term = Request.Query["term"];
        _store.Find("fixed", db);
        _log.Find(term, db);
        _missing.Find(term, db);
        var Archive = Services.Get();
        Archive.Find(term, db);
    }
}
