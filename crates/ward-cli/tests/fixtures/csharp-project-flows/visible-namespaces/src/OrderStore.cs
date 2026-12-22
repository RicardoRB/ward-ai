using Microsoft.Data.SqlClient;
namespace App;

public class OrderStore
{
    public void Find(string text, SqlConnection db)
    {
        var command = new SqlCommand("SELECT * FROM p WHERE n = '" + text + "'", db);
        command.ExecuteReader();
    }
}
