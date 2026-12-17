import com.mongodb.client.MongoCollection
import com.mongodb.client.model.Filters
import javax.servlet.http.HttpServletRequest
import org.bson.Document

class Orders {
    fun parsed(request: HttpServletRequest, orders: MongoCollection<Document>) {
        val filter = Document.parse(request.getParameter("filter"))
        orders.find(filter)
    }

    fun script(request: HttpServletRequest, orders: MongoCollection<Document>) {
        val value = request.getParameter("name") ?: ""
        orders.find(Filters.where("this.name == '$value'"))
    }
}
