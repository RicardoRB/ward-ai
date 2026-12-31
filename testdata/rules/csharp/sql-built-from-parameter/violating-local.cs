using System.Data.SqlClient;

public class Users
{
    private const string Table = "users";

    public void Grow(SqlConnection c, string id)
    {
        var command = new SqlCommand("select * from " + Table, c);
        var text = command.CommandText;
        text += id;
        command.CommandText = text;
    }
}
