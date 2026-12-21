def bound(cursor, n):
    cursor.execute("SELECT generate_series(1, %s)", [n])


def bound_query(cursor, n):
    query = "SELECT generate_series(1, %s)"
    cursor.execute(query, [n])


def constant(cursor):
    cursor.execute(f"SELECT count(*) FROM users")


def converted(cursor, n):
    count = int(n)
    cursor.execute(f"SELECT generate_series(1, {count})")


def not_a_cursor(executor, n):
    executor.execute(f"echo {n}")


users_table = make_table()


def bound_statement(conn, name):
    conn.execute(users_table.insert().values(name=name))


def bound_text(conn, id_):
    conn.execute(text("SELECT * FROM t WHERE id = :id"), {"id": id_})


def bound_statement_of_parameter(conn, table, name):
    conn.execute(table.insert().values(name=name))


connection = get_connection()


def quoted_identifier(cursor, column):
    cursor.execute("SELECT %s FROM t" % connection.ops.quote_name(column))


def quoted_identifier_assigned(cursor, column):
    sql = "SELECT %s FROM t" % connection.ops.quote_name(column)
    cursor.execute(sql)


def quoted_identifiers(self, cursor, table, column):
    sql = "ALTER TABLE %s DROP COLUMN %s" % (
        self.quote_name(table),
        self.quote_name(column),
    )
    cursor.execute(sql)


def placeholders(cursor, ids):
    sql = "SELECT 1 FROM t WHERE id IN (%s)" % ", ".join(["%s"] * len(ids))
    cursor.execute(sql, ids)


quote_of_the_module = connection.ops.quote_name


def quoted_through_a_local_alias(cursor, column):
    qn = connection.ops.quote_name
    sql = "SELECT %s FROM t" % qn(column)
    cursor.execute(sql)


def quoted_through_a_bound_method_of_self(self, cursor, table, column):
    quote = self.quote_name
    sql = "ALTER TABLE %s DROP COLUMN %s" % (quote(table), quote(column))
    cursor.execute(sql)


def quoted_through_an_alias_of_the_module(cursor, column):
    sql = "SELECT %s FROM t" % quote_of_the_module(column)
    cursor.execute(sql)


qn = connection.ops.quote_name


def built_module_alias(cursor, table):
    sql = "SELECT COUNT(*) FROM %s" % qn(table)
    cursor.execute(sql)


def built_local_alias(cursor, column, table):
    qn = connection.ops.quote_name
    sql = "SELECT %s FROM %s" % (qn(column), qn(table))
    cursor.execute(sql)


def built_fstring(cursor, column, table):
    qn = connection.ops.quote_name
    sql = f"SELECT {qn(column)} FROM {qn(table)} WHERE id = %s"
    cursor.execute(sql, [1])


def built_format(cursor, table):
    qn = connection.ops.quote_name
    sql = "DELETE FROM {}".format(qn(table))
    cursor.execute(sql)


def built_of_the_editor(schema_editor, table):
    qn = schema_editor.connection.ops.quote_name
    sql = "DROP TABLE %s" % qn(table)
    schema_editor.execute(sql)


def built_of_the_editor_method(schema_editor, table):
    q = schema_editor.quote_name
    schema_editor.execute("ALTER TABLE %s ADD x int" % q(table))


def built_with_a_second_local_alias(cursor, table):
    qn = connection.ops.quote_name
    cursor.execute(f"TRUNCATE {qn(table)}")


def stored_built(cursor, name):
    table = connection.ops.quote_name(name)
    sql = "SELECT COUNT(*) FROM %s" % table
    cursor.execute(sql)


def stored_built_fstring(cursor, name):
    qn = connection.ops.quote_name
    table = qn(name)
    sql = f"SELECT COUNT(*) FROM {table}"
    cursor.execute(sql)


def stored_built_join(cursor, columns, name):
    qn = connection.ops.quote_name
    cols = ", ".join(qn(c) for c in columns)
    sql = "SELECT %s FROM %s" % (cols, qn(name))
    cursor.execute(sql)


def stored_executed_directly(cursor, name):
    table = connection.ops.quote_name(name)
    cursor.execute("SELECT COUNT(*) FROM " + table)


def choice_in_an_f_string(conn, on):
    conn.execute(f"PRAGMA foreign_keys = {'ON' if on else 'OFF'}")


def choice_in_a_sum(conn, on):
    conn.execute("PRAGMA foreign_keys = " + ("ON" if on else "OFF"))


def choice_of_the_order(cursor, descending):
    cursor.execute(f"SELECT name FROM t ORDER BY name {'DESC' if descending else 'ASC'}")
