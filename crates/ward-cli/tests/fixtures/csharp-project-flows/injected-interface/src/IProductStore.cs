using Microsoft.Data.SqlClient;
namespace App.Data;

public interface IProductStore
{
    void Find(string text, SqlConnection db);
}

public interface IOrderStore
{
    void Find(string text, SqlConnection db);
}
