def bound(cursor, name):
    cursor.execute("select * from users where name = %s", (name,))


def constant(cursor):
    cursor.execute("select count(*) from users")


def plain(cursor):
    cursor.execute(f"select count(*) from users")


def quoted_identifier(cursor, connection, column):
    cursor.execute("SELECT %s FROM t" % connection.ops.quote_name(column))


class DropEditor(BaseDatabaseSchemaEditor):
    def quoted_identifiers(self, cursor, table, column):
        cursor.execute("ALTER TABLE %s DROP COLUMN %s" % (self.quote_name(table), self.quote_name(column)))


def quoted_with_parameters(cursor, connection, column, value):
    cursor.execute("SELECT %s FROM t WHERE x = %%s" % connection.ops.quote_name(column), [value])


def quoted_format(cursor, schema_editor, column):
    cursor.execute("SELECT {} FROM t".format(schema_editor.quote_name(column)))


def quoted_fstring(cursor, connection, column):
    cursor.execute(f"SELECT {connection.ops.quote_name(column)} FROM t")


def quoted_concatenation(cursor, connection, column):
    cursor.execute("SELECT " + connection.ops.quote_name(column) + " FROM t")


def placeholders(cursor, ids):
    cursor.execute("SELECT 1 FROM t WHERE id IN (%s)" % ", ".join(["%s"] * len(ids)), ids)



quote = connection.ops.quote_name
editor_quote = schema_editor.quote_name


def aliased_percent(cursor, column):
    cursor.execute("SELECT %s FROM t" % quote(column))


def aliased_tuple(cursor, table, column):
    cursor.execute("ALTER TABLE %s DROP COLUMN %s" % (quote(table), quote(column)))


def aliased_format(cursor, column):
    cursor.execute("SELECT {} FROM t".format(editor_quote(column)))


def aliased_fstring(cursor, column):
    cursor.execute(f"SELECT {quote(column)} FROM t")


def aliased_concatenation(cursor, column):
    cursor.execute("SELECT " + quote(column) + " FROM t")


qn = connection.ops.quote_name
q = schema_editor.quote_name


def qn_module_alias(cursor, table):
    cursor.execute("SELECT COUNT(*) FROM %s" % qn(table))


def qn_local_alias(cursor, connection, column, table):
    qn = connection.ops.quote_name
    cursor.execute("SELECT %s FROM %s" % (qn(column), qn(table)))


def qn_of_the_editor(schema_editor, table):
    qn = schema_editor.connection.ops.quote_name
    schema_editor.execute("DROP TABLE %s" % qn(table))


def qn_of_self(self, cursor, table):
    qn = self.connection.ops.quote_name
    cursor.execute("DROP TABLE %s" % qn(table))


def q_of_the_editor_method(schema_editor, table):
    q = schema_editor.quote_name
    schema_editor.execute("ALTER TABLE %s ADD x int" % q(table))


def qn_with_parameters(cursor, connection, table, value):
    qn = connection.ops.quote_name
    cursor.execute("SELECT * FROM %s WHERE id = %%s" % qn(table), [value])


def qn_fstring(cursor, connection, table):
    qn = connection.ops.quote_name
    cursor.execute(f"TRUNCATE {qn(table)}")


def qn_format(cursor, connection, table):
    qn = connection.ops.quote_name
    cursor.execute("DELETE FROM {}".format(qn(table)))


def qn_concatenation(cursor, connection, table):
    qn = connection.ops.quote_name
    cursor.execute("ANALYZE " + qn(table))


def qn_module_alias_after_local_one(cursor, table):
    cursor.execute("ANALYZE " + q(table))


def stored_percent(cursor, connection, name):
    table = connection.ops.quote_name(name)
    cursor.execute("SELECT COUNT(*) FROM %s" % table)


def stored_fstring(cursor, connection, name):
    qn = connection.ops.quote_name
    table = qn(name)
    cursor.execute(f"SELECT COUNT(*) FROM {table}")


def stored_format(cursor, connection, name):
    qn = connection.ops.quote_name
    table = qn(name)
    cursor.execute("SELECT COUNT(*) FROM {}".format(table))


def stored_concatenation(cursor, connection, name):
    qn = connection.ops.quote_name
    table = qn(name)
    cursor.execute("SELECT COUNT(*) FROM " + table)


def stored_tuple(cursor, connection, col, name):
    qn = connection.ops.quote_name
    table = qn(name)
    cursor.execute("SELECT %s FROM %s" % (qn(col), table))


def stored_join_generator(cursor, connection, columns, name):
    qn = connection.ops.quote_name
    table = qn(name)
    cols = ", ".join(qn(c) for c in columns)
    cursor.execute("SELECT %s FROM %s" % (cols, table))


def stored_join_list(cursor, connection, columns, name):
    qn = connection.ops.quote_name
    cols = ", ".join([qn(c) for c in columns])
    cursor.execute(f"SELECT {cols} FROM {qn(name)}")


def stored_with_parameters(cursor, connection, name, value):
    table = connection.ops.quote_name(name)
    cursor.execute("SELECT * FROM %s WHERE id = %%s" % table, [value])


class MappingEditor(BaseDatabaseSchemaEditor):
    def drop_default(self, table_name, column_name):
        self.execute(
            "ALTER TABLE %(table)s ALTER %(column)s DROP DEFAULT"
            % {
                "table": self.quote_name(table_name),
                "column": self.quote_name(column_name),
            }
        )

    def drop_default_through_an_alias(self, table_name):
        qn = self.quote_name
        self.execute("ALTER TABLE %(table)s DROP x" % {"table": qn(table_name)})

    def drop_default_through_a_local(self, table_name):
        table = self.quote_name(table_name)
        self.execute(f"ALTER TABLE {table} DROP x")

    def nested_function(self, table_name):
        def inner():
            self.execute("DROP TABLE %s" % self.quote_name(table_name))

        inner()


class QualifiedEditor(schema.BaseDatabaseSchemaEditor):
    def drop(self, table_name):
        self.execute("DROP TABLE %s" % self.quote_name(table_name))


def mapping_inline(cursor, connection, table_name):
    cursor.execute("DROP TABLE %(table)s" % {"table": connection.ops.quote_name(table_name)})


def mapping_inline_two_keys(cursor, connection, table_name, column_name):
    qn = connection.ops.quote_name
    cursor.execute(
        "ALTER TABLE %(t)s DROP %(c)s" % {"t": qn(table_name), "c": qn(column_name)},
    )


def mapping_with_a_fixed_string(cursor, connection, table_name):
    cursor.execute("ALTER TABLE %(t)s ADD %(kind)s" % {"t": connection.ops.quote_name(table_name), "kind": "x int"})


def mapping_stored(cursor, connection, name):
    params = {"dbname": connection.ops.quote_name(name)}
    cursor.execute("DROP DATABASE %(dbname)s" % params)


def mapping_stored_through_an_alias(cursor, connection, name, owner):
    qn = connection.ops.quote_name
    params = {"dbname": qn(name), "owner": qn(owner)}
    cursor.execute("CREATE DATABASE %(dbname)s OWNER %(owner)s" % params)


def mapping_of_quoted_locals(cursor, connection, name, owner):
    qn = connection.ops.quote_name
    db = qn(name)
    who = qn(owner)
    params = {"dbname": db, "owner": who, "x": "UTF8"}
    cursor.execute("CREATE DATABASE %(dbname)s OWNER %(owner)s ENCODING %(x)s" % params)


def mapping_of_a_schema_editor(schema_editor, table_name):
    schema_editor.execute("DROP TABLE %(t)s" % {"t": schema_editor.quote_name(table_name)})


def grown_dict_joined(schema_editor, name, column, unique):
    options = {"column": schema_editor.quote_name(column)}
    if unique:
        options["unique"] = "true"
    schema_editor.execute(
        "CREATE THING %(name)s (%(opts)s)"
        % {
            "name": schema_editor.quote_name(name),
            "opts": ", ".join(f"{key}={val}" for key, val in options.items()),
        }
    )


def grown_dict_joined_by_a_list(schema_editor, name, column):
    options = {"column": schema_editor.quote_name(column)}
    options["kind"] = "btree"
    schema_editor.execute(
        "CREATE THING %s (%s)" % (schema_editor.quote_name(name), ", ".join([f"{k}={v}" for k, v in options.items()]))
    )


def grown_dict_joined_by_concatenation(schema_editor, name, column):
    options = {"column": schema_editor.quote_name(column)}
    schema_editor.execute("CREATE THING " + schema_editor.quote_name(name) + " (" + ", ".join(k + "=" + v for k, v in options.items()) + ")")


def grown_dict_joined_by_a_format(schema_editor, name, column):
    options = {"column": schema_editor.quote_name(column)}
    schema_editor.execute(
        "CREATE THING %(name)s (%(opts)s)"
        % {"name": schema_editor.quote_name(name), "opts": ", ".join("%s=%s" % (k, v) for k, v in options.items())}
    )


def grown_dict_keys_and_values(schema_editor, name, column):
    options = {"column": schema_editor.quote_name(column)}
    options["unique"] = "true"
    schema_editor.execute(
        "CREATE THING %(name)s (%(keys)s) VALUES (%(vals)s)"
        % {
            "name": schema_editor.quote_name(name),
            "keys": ", ".join(k for k in options.keys()),
            "vals": ", ".join(v for v in options.values()),
        }
    )


def grown_dict_with_a_quoted_value(schema_editor, name, column, other):
    qn = schema_editor.quote_name
    options = {"column": qn(column)}
    options["other"] = qn(other)
    schema_editor.execute(
        "CREATE THING %(name)s (%(opts)s)"
        % {"name": qn(name), "opts": ", ".join(f"{key}={val}" for key, val in options.items())}
    )


def grown_dict_joined_into_a_local(schema_editor, name, column, unique):
    options = {"column": schema_editor.quote_name(column)}
    if unique:
        options["unique"] = "true"
    opts = ", ".join(f"{key}={val}" for key, val in options.items())
    schema_editor.execute("CREATE THING %s (%s)" % (schema_editor.quote_name(name), opts))


def grown_dict_formatted(schema_editor, name, column, unique):
    options = {"name": schema_editor.quote_name(name)}
    if unique:
        options["column"] = schema_editor.quote_name(column)
    schema_editor.execute("CREATE THING %(name)s" % options)


def choices_between_two_literals(conn, on):
    conn.execute(f"PRAGMA foreign_keys = {'ON' if on else 'OFF'}")
    conn.execute("PRAGMA a = %s" % ("ON" if on else "OFF"))
    conn.execute("PRAGMA a = " + ("ON" if on else "OFF"))
    conn.execute("PRAGMA a = {}".format("ON" if on else "OFF"))
