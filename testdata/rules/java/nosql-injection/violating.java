import com.mongodb.client.MongoCollection;
import com.mongodb.client.model.Filters;
import javax.servlet.http.HttpServletRequest;
import org.bson.Document;

class Orders {
  void parsed(HttpServletRequest request, MongoCollection<Document> orders) {
    Document filter = Document.parse(request.getParameter("filter"));
    orders.find(filter);
  }

  void script(HttpServletRequest request, MongoCollection<Document> orders) {
    String value = request.getParameter("name");
    orders.find(Filters.where("this.name == '" + value + "'"));
  }
}
