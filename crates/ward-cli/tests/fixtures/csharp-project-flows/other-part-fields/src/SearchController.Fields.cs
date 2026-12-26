using App.Data;
namespace App.Web;

public partial class SearchController
{
    private readonly ProductStore _store;
    private readonly AuditLog _log;
    private ProductStore Products { get; set; }
    private ProductStore Archive { get; set; }
}
