using Microsoft.Data.SqlClient;
namespace App.Data;

public class QuietStore : Middle
{
    public new void Run(string text, SqlConnection db)
    {
    }
}
