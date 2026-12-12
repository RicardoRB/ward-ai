import com.mongodb.client.MongoCollection
import com.mongodb.client.model.Filters
import javax.servlet.http.HttpServletRequest
import org.bson.Document

class Orders {
    fun typed(request: HttpServletRequest, orders: MongoCollection<Document>) {
        orders.find(Filters.eq("name", request.getParameter("name")))
    }

    fun constant(request: HttpServletRequest, orders: MongoCollection<Document>) {
        val unused = request.getParameter("filter")
        orders.find(Document.parse("{ \"status\": \"open\" }"))
    }

    fun numeric(request: HttpServletRequest, orders: MongoCollection<Document>) {
        val limit = Integer.parseInt(request.getParameter("limit"))
        orders.find(Document.parse("{ \"limit\": $limit }"))
    }
}
