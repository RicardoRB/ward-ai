using Microsoft.Data.SqlClient;
namespace App.Data;

public static class BaseQueries
{
    public static void Purge(this StoreBase store, string text, SqlConnection db)
    {
        var command = new SqlCommand("SELECT * FROM p WHERE n = '" + text + "'", db);
        command.ExecuteReader();
    }
}
