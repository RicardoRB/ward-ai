using Microsoft.AspNetCore.Mvc;
using Microsoft.Data.SqlClient;
namespace App.Web;

public class SearchBase : ControllerBase
{
    protected void Find(string text, SqlConnection db)
    {
        var command = new SqlCommand("SELECT * FROM p WHERE n = '" + text + "'", db);
        command.ExecuteReader();
    }

    protected virtual void Load(string text, SqlConnection db)
    {
        var command = new SqlCommand("SELECT * FROM p WHERE n = '" + text + "'", db);
        command.ExecuteReader();
    }
}
