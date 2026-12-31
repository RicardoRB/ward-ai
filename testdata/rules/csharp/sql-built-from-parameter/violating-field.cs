using System.Data.SqlClient;

public class Users
{
    private const string Table = "users";
    private readonly SqlCommand command = new SqlCommand("select * from " + Table, null);

    public void Grow(string id)
    {
        command.CommandText += id;
    }
}
