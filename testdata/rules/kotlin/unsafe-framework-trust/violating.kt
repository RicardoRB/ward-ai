import kotlinx.html.FlowContent
import kotlinx.html.div
import kotlinx.html.unsafe

fun FlowContent.comment(text: String) {
    div {
        unsafe {
            raw(text)
            raw("<b>$text</b>")
        }
    }
}
