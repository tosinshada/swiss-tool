# tools/sql Specification

## Purpose
The SQL formatter lays out or minifies SQL for the main database dialects without changing what the query says, and expands SQL Server `sp_executesql` calls into SQL that can be run.

## Requirements

### Requirement: Modes and options
The SQL formatter page SHALL offer a choice of Format and Minify, a Dialect choice of Standard SQL, SQL Server, PostgreSQL, MySQL, SQLite and Oracle, and a Keywords choice of Keep, UPPER and lower. For Format it SHALL also offer an Indent choice of 2 spaces, 4 spaces or Tab, and a Commas choice of After and Before. It SHALL open with Format, Standard SQL, Keep, 2 spaces and After the first time it is opened in a run, and SHALL keep the choices and the input while the app stays open. The input and output SHALL be code editors with SQL highlighting; the output SHALL be read-only, with Copy and Save as file buttons, and SHALL update as the user types or changes a choice. With empty input, the output SHALL show the hint "Paste or type SQL to format it".

#### Scenario: Defaults
- **WHEN** the user opens SQL formatter for the first time since the app started
- **THEN** Format, Standard SQL, Keep, 2 spaces and commas After are selected and the output shows the hint

### Requirement: The query is never changed
Format and Minify SHALL change only whitespace and the letter case of keywords, except that Minify also removes comments. String literals, quoted identifiers, numbers, operators, parameters, unquoted names and the order of everything SHALL stay exactly as written. A word SHALL have its case changed only when it is a keyword in the chosen dialect and is not quoted, not part of a dotted name and not a parameter.

#### Scenario: Strings and names kept
- **WHEN** Keywords is UPPER and the input is `select "Select", 'from  x', t.order from t`
- **THEN** the output holds `SELECT`, `"Select"`, `'from  x'`, `t.order` and `FROM`

#### Scenario: Dialect syntax kept
- **WHEN** the dialect is PostgreSQL and the input contains `$body$ select  1 $body$` and `data->>'id'`
- **THEN** both appear in the output exactly as written

### Requirement: Format
Format SHALL put each main clause (such as `SELECT`, `FROM`, `WHERE`, `GROUP BY`, `HAVING`, `ORDER BY`, `LIMIT`, `VALUES`, `SET` and `UNION`) on its own line, with its contents on the lines below, indented one level. Each item of a comma-separated list at the top of a clause, each join, and each `AND` or `OR` outside parentheses SHALL start a new line; the `AND` of a `BETWEEN` SHALL NOT. Subqueries in parentheses SHALL be laid out by the same rules, one level deeper. `CASE` expressions longer than 60 characters SHALL put each `WHEN`, `ELSE` and `END` on its own line. Other parentheses SHALL stay on one line up to 60 characters and be split at their commas beyond that. `AND` and `OR` inside a `CASE` expression SHALL stay on its line. Statements SHALL be separated by a blank line, except that `DECLARE` statements in a row SHALL be on consecutive lines. In SQL Server, a word at the start of a line that can only start a statement SHALL start a new one even without a `;`. Comments SHALL be kept beside or above the code they were written with. With Commas set to Before, the comma SHALL start the line of the item that follows it.

#### Scenario: Simple query
- **WHEN** the input is `select id, name from users where active = 1 and age between 18 and 65`
- **THEN** the output is these lines: `select`, `  id,`, `  name`, `from`, `  users`, `where`, `  active = 1`, `  and age between 18 and 65`

#### Scenario: Join
- **WHEN** the input is `select * from users u join orders o on o.user_id = u.id`
- **THEN** `users u` and `join orders o on o.user_id = u.id` are on separate lines under `from`, both indented one level

#### Scenario: Commas before
- **WHEN** Commas is Before and the input is `select id, name from users`
- **THEN** the lines under `select` are `  id` and `  , name`

#### Scenario: Formatting twice
- **WHEN** formatted output is formatted again with the same options
- **THEN** the result is the same

#### Scenario: Client commands
- **WHEN** the dialect is SQL Server and the input is `select 1`, `GO` and `select 2` on three lines
- **THEN** `GO` has a line to itself in both Format and Minify

### Requirement: Minify
Minify SHALL remove comments and reduce each run of whitespace outside strings and quoted names to one space, or to nothing where the parts still read the same without it. Comments that carry instructions to the database, starting `/*+` or `/*!`, SHALL be kept. The line break SHALL be kept around lines meant for the client, such as `GO`, and between two strings on separate lines, because it changes what they mean.

#### Scenario: Line comment removed
- **WHEN** the input is `select id -- the key` followed by a line break and `from users`
- **THEN** the output is `select id from users`

#### Scenario: Hint kept
- **WHEN** the dialect is Oracle and the input is `select /*+ FULL(t) */ * from t`
- **THEN** the output still contains `/*+ FULL(t) */`

### Requirement: Expand sp_executesql
With SQL Server chosen, the page SHALL offer an "Expand sp_executesql" switch, on by default. When it is on, each `EXEC` or `EXECUTE` of `sp_executesql` (with or without `sys.`, in any letter case) whose statement is a string literal SHALL be replaced by one `DECLARE` line for each parameter, giving its type and value, then the inner statement with its doubled quotes undone. Parameters SHALL be matched by name, or by position when they are given without names. The result SHALL then be formatted or minified like any other SQL. A note SHALL say how many calls were expanded. A call that cannot be expanded, such as one whose statement is a variable, SHALL be kept as written, with a note saying why.

#### Scenario: Profiler output
- **WHEN** the input is `exec sp_executesql N'SELECT * FROM Users WHERE Id = @id AND Name = @name',N'@id int,@name nvarchar(50)',@id=5,@name=N'O''Brien'`
- **THEN** the output declares `@id int = 5` and `@name nvarchar(50) = N'O''Brien'`, followed by the formatted `SELECT`, which still uses `@id` and `@name`

#### Scenario: Type with a comma
- **WHEN** the parameter list is `N'@price decimal(18,2),@n int'` with values `9.99` and `3`
- **THEN** two parameters are declared, `@price decimal(18,2) = 9.99` and `@n int = 3`

#### Scenario: Statement in a variable
- **WHEN** the input is `exec sp_executesql @sql`
- **THEN** the call is formatted as it is and a note says the statement is in a variable, so it cannot be expanded

### Requirement: Errors and warnings
The page SHALL say that it formats SQL and does not check that a query is valid. A string, quoted name or block comment that is never closed SHALL leave the input unchanged, clear the output and show an error with the line and column where it opened; choosing the error SHALL move the cursor there. Parentheses that do not balance SHALL still be formatted, with a warning that gives the line and column of the first one without a partner.

#### Scenario: Unclosed string
- **WHEN** the input is `select 'abc from t`
- **THEN** the error points to line 1, column 8 and says the text that starts there has no closing quote

#### Scenario: Missing parenthesis
- **WHEN** the input is `select (a + b from t`
- **THEN** the output is formatted and a warning points to the parenthesis at line 1, column 8

### Requirement: Large input
Input over 1 MB SHALL be formatted in the background with a working state, keeping the window responsive, and only the result for the newest input SHALL be shown.

#### Scenario: Large script
- **WHEN** the user pastes a 5 MB script
- **THEN** the output shows "Working…" until the result appears, and the window stays responsive
