using Microsoft.AspNetCore.Mvc;
using Microsoft.Data.SqlClient;
using App.Data;
namespace App.Web;

public class SearchController : ControllerBase
{
    private readonly IStores _stores;

    public void Local(SqlConnection db)
    {
        string term = Request.Query["term"];
        var store = Stores.Create();
        store.Find(term, db);
    }

    public void Chained(SqlConnection db)
    {
        string term = Request.Query["term"];
        Stores.Create().Find(term, db);
    }

    public void Injected(SqlConnection db)
    {
        string term = Request.Query["term"];
        var store = _stores.Make();
        store.Find(term, db);
    }

    public void Own(SqlConnection db)
    {
        string term = Request.Query["term"];
        var store = Build();
        store.Find(term, db);
    }

    public async Task Awaited(Stores stores, SqlConnection db)
    {
        string term = Request.Query["term"];
        var store = await stores.OpenAsync();
        store.Find(term, db);
    }

    public void Silent(SqlConnection db)
    {
        string term = Request.Query["term"];
        Stores.Create().Find("fixed", db);
        Stores.Log().Find(term, db);
        var any = Stores.Anything();
        any.Find(term, db);
        var other = Missing.Create();
        other.Find(term, db);
    }

    private ProductStore Build() => new ProductStore();
}
