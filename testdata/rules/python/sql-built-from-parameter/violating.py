def seq(cursor, n):
    cursor.execute(f"SELECT generate_series(1, {n})")


def triple(cursor, n):
    cursor.execute(
        f"""
        SELECT generate_series(1, {n})
        """
    )


def assigned(cursor, n):
    query = f"SELECT generate_series(1, {n})"
    cursor.execute(query)


def concatenated(cursor, n):
    query = "SELECT generate_series(1, " + str(n) + ")"
    cursor.execute(query)


def percent(self, table):
    self.cursor.execute("SELECT * FROM %s" % table)


def through_cursor_call(connection, column):
    connection.cursor().execute("SELECT {} FROM t".format(column))


def f_string(cursor, id_):
    cursor.execute(f"SELECT * FROM t WHERE id = {id_}")


def plus(cursor, id_):
    cursor.execute("SELECT * FROM t WHERE id = " + id_)


def percent_operator(cursor, id_):
    cursor.execute("SELECT * FROM t WHERE id = %s" % id_)


connection = get_connection()
helper = get_helper()


def quoted_and_raw(cursor, column, value):
    sql = "SELECT %s FROM t WHERE x = '%s'" % (connection.ops.quote_name(column), value)
    cursor.execute(sql)


def joined_values(cursor, names):
    sql = "SELECT 1 FROM t WHERE name IN (%s)" % ", ".join(names)
    cursor.execute(sql)


def quote_of_another_object(cursor, column):
    sql = "SELECT %s FROM t" % helper.quote_name(column)
    cursor.execute(sql)


sanitizing = connection.ops.quote_name


def alias_of_another_object(cursor, column):
    qn = helper.quote_name
    sql = "SELECT %s FROM t" % qn(column)
    cursor.execute(sql)


def alias_of_an_unrelated_function(cursor, column):
    qn = str.upper
    sql = "SELECT %s FROM t" % qn(column)
    cursor.execute(sql)


def alias_of_the_module_is_a_parameter(cursor, sanitizing, column):
    sql = "SELECT %s FROM t" % sanitizing(column)
    cursor.execute(sql)


def alias_that_is_rebound(cursor, column):
    quote = connection.ops.quote_name
    quote = helper.quote_name
    sql = "SELECT %s FROM t" % quote(column)
    cursor.execute(sql)


from vendor.sql import quote_name as imported_quote


def alias_of_an_imported_function(cursor, column):
    sql = "SELECT %s FROM t" % imported_quote(column)
    cursor.execute(sql)


def quoted_alias_with_raw_value(cursor, column, value):
    qn = connection.ops.quote_name
    sql = "SELECT %s FROM t WHERE x = '%s'" % (qn(column), value)
    cursor.execute(sql)


def near_local_alias_of_a_builtin(cursor, column):
    qn = str.upper
    sql = "SELECT %s FROM t" % qn(column)
    cursor.execute(sql)


def near_local_alias_of_an_unknown_object(cursor, column):
    qn = helper.quote_name
    sql = "SELECT %s FROM t" % qn(column)
    cursor.execute(sql)


def near_alias_shadowed_by_a_parameter(cursor, qn, column):
    sql = "SELECT %s FROM t" % qn(column)
    cursor.execute(sql)


def near_one_quoted_one_raw(cursor, column, value):
    qn = connection.ops.quote_name
    sql = "SELECT %s FROM t WHERE x = '%s'" % (qn(column), value)
    cursor.execute(sql)


def stored_then_raw(cursor, name):
    table = connection.ops.quote_name(name)
    table = name
    sql = "SELECT COUNT(*) FROM %s" % table
    cursor.execute(sql)


def stored_parameter(cursor, table):
    sql = "SELECT COUNT(*) FROM %s" % table
    cursor.execute(sql)


def stored_join_over_raw(cursor, columns, name):
    cols = ", ".join(c for c in columns)
    sql = "SELECT %s FROM %s" % (cols, name)
    cursor.execute(sql)


def choice_with_a_parameter_branch(conn, on, name):
    conn.execute(f"PRAGMA x = {name if on else 'OFF'}")  # <-


def choice_next_to_a_parameter(conn, on, name):
    conn.execute(f"PRAGMA {name} = {'ON' if on else 'OFF'}")  # <-


def choice_of_two_parameters(conn, on, first, second):
    conn.execute(f"PRAGMA x = {first if on else second}")  # <-


def choice_with_a_parameter_in_the_sum(conn, on, name):
    conn.execute("PRAGMA " + name + " = " + ("ON" if on else "OFF"))  # <-
