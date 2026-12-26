using Microsoft.Data.SqlClient;
namespace App.Data;

public static class Queries
{
    public static void Search(this string text, SqlConnection db)
    {
        var command = new SqlCommand("SELECT * FROM p WHERE n = '" + text + "'", db);
        command.ExecuteReader();
    }

    public static void Load(this ProductStore store, string text, SqlConnection db)
    {
        var command = new SqlCommand("SELECT * FROM p WHERE n = '" + text + "'", db);
        command.ExecuteReader();
    }
}
