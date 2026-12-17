import kotlinx.html.FlowContent
import kotlinx.html.div
import kotlinx.html.unsafe

fun FlowContent.comment(text: String) {
    div {
        unsafe {
            raw("<hr>")
            +text
        }
        +"raw(text)"
        // raw(text) writes the markup unescaped
    }
}
