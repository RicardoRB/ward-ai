using Microsoft.Data.SqlClient;
namespace App.Data;

public static class Numbers
{
    public static void Count(this int number, SqlConnection db)
    {
        var command = new SqlCommand("SELECT * FROM p WHERE n = '" + number + "'", db);
        command.ExecuteReader();
    }
}
