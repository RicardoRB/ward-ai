using Microsoft.AspNetCore.Mvc;
using Microsoft.Data.SqlClient;
using App.Data;
namespace App.Web;

public class FieldController : ControllerBase
{
    private readonly ProductStore _store = new ProductStore();
    private ProductStore Property { get; } = new ProductStore();

    public IActionResult Field(SqlConnection db)
    {
        _store.Find(Request.Query["term"], db);
        return Ok();
    }

    public IActionResult This(SqlConnection db)
    {
        this._store.Find(Request.Query["term"], db);
        return Ok();
    }

    public IActionResult Auto(SqlConnection db)
    {
        Property.Find(Request.Query["term"], db);
        return Ok();
    }

    public IActionResult Shadowed(SqlConnection db)
    {
        var _store = Services.Get();
        _store.Find(Request.Query["term"], db);
        return Ok();
    }
}

public class PrimaryController(ProductStore products) : ControllerBase
{
    public IActionResult Primary(SqlConnection db)
    {
        products.Find(Request.Query["term"], db);
        return Ok();
    }
}

public class OtherController : ControllerBase
{
    public IActionResult Unknown(SqlConnection db)
    {
        _store.Find(Request.Query["term"], db);
        products.Find(Request.Query["term"], db);
        return Ok();
    }
}
