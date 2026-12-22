using Microsoft.Data.SqlClient;
namespace App.Data;

public static class Global
{
    public static void Fetch(string text, SqlConnection db)
    {
        var command = new SqlCommand("SELECT * FROM p WHERE n = '" + text + "'", db);
        command.ExecuteReader();
    }
}
