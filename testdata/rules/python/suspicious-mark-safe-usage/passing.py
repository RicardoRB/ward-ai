from django.utils.html import escape

html = escape(text)

# mark_safe(text)
_quoted = 'mark_safe(text)'
banner = mark_safe("<b>fixed</b>")
other = safestring.mark_safe("""<i>fixed</i>""")
