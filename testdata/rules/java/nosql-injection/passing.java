import com.mongodb.client.MongoCollection;
import com.mongodb.client.model.Filters;
import javax.servlet.http.HttpServletRequest;
import org.bson.Document;

class Orders {
  void typed(HttpServletRequest request, MongoCollection<Document> orders) {
    orders.find(Filters.eq("name", request.getParameter("name")));
  }

  void constant(HttpServletRequest request, MongoCollection<Document> orders) {
    String unused = request.getParameter("filter");
    orders.find(Document.parse("{ \"status\": \"open\" }"));
  }

  void numeric(HttpServletRequest request, MongoCollection<Document> orders) {
    int limit = Integer.parseInt(request.getParameter("limit"));
    orders.find(Document.parse("{ \"limit\": " + limit + " }"));
  }

  // Document.parse(request.getParameter("filter"))
  String quoted = "Document.parse(request.getParameter(\"filter\"))";
}
