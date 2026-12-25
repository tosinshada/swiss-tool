use super::*;

fn dialect(dialect: Dialect) -> Options {
    Options {
        dialect,
        ..Options::default()
    }
}

fn fmt(text: &str) -> String {
    format(text, Options::default()).unwrap()
}

fn fmt_in(text: &str, d: Dialect) -> String {
    format(text, dialect(d)).unwrap()
}

fn min_in(text: &str, d: Dialect) -> String {
    minify(text, dialect(d)).unwrap()
}

/// Queries for each dialect, used by every test that must hold for all of them.
const FIXTURES: &[(Dialect, &str)] = &[
    (
        Dialect::Standard,
        "select id, name from users where active = 1 and age between 18 and 65",
    ),
    (
        Dialect::Standard,
        "with a as (select 1 as n), b(x) as (select n from a where n in (select 2)) select * from a join b on a.n=b.x and a.n<>3 order by 1 desc, 2 limit 10 offset 5;select 2",
    ),
    (
        Dialect::Standard,
        "insert into t (a, b) values (1, 'x'), (2, 'it''s'); update t set a = 1, b = b||'z' where a = 2; delete from t where not exists (select 1 from u where u.id=t.id)",
    ),
    (
        Dialect::Standard,
        "select case when a=1 then 'one' when a=2 then 'two' else 'many, many more than that' end as n, count(*) over (partition by a order by b) from t group by a having count(*)>1 union all select 1,2",
    ),
    (
        Dialect::Standard,
        "select extract(year from d), a is distinct from b, `a  b`, [c  d] from t",
    ),
    (
        Dialect::Standard,
        "-- top\nselect a, -- first\n b /* second */, c\n/* own\n line */ from t -- end\n;\n-- last",
    ),
    (
        Dialect::Standard,
        "select 'a'\n 'b' from t where (a and b) or c",
    ),
    (
        Dialect::Standard,
        "create table t (id integer primary key, name varchar(50) not null, price decimal(18, 2) default 0, constraint c check (price > 0))",
    ),
    (
        Dialect::SqlServer,
        "SET NOCOUNT ON\nDECLARE @a int = 1\nDECLARE @b nvarchar(max)\nselect top (10) [Order Details].*, N'x''y', #t.a into #u from #t with (nolock) cross apply f(@a) x where a=@a\nGO\nexec dbo.p @a, @b output\ngo 5\nselect @@rowcount",
    ),
    (
        Dialect::SqlServer,
        "create procedure p @x int as begin set nocount on; if @x = 1 begin select 1; end else begin select 2 end; begin try select 1/0 end try begin catch throw; end catch end",
    ),
    (
        Dialect::SqlServer,
        "merge into t using s on t.id=s.id when matched and s.x>1 then update set a=s.a, b=s.b when not matched then insert (a,b) values (s.a,s.b) output $action, inserted.*;",
    ),
    (
        Dialect::SqlServer,
        "select /* a /* nested */ b */ 1 from t for json path",
    ),
    (
        Dialect::PostgreSql,
        "select distinct on (a) a, data->>'id', x::text, e'it\\'s', $1, array[1,2], tags @> '{a}', b ? 'k' from only t where a ~* 'x' and b = any($2) returning a",
    ),
    (
        Dialect::PostgreSql,
        "create function f() returns int as $body$ select  1 $body$ language sql; insert into t values (1) on conflict (id) do update set a = excluded.a where t.a<>1 returning *",
    ),
    (
        Dialect::PostgreSql,
        "\\timing on\nselect a=-1, a@-1, $$x$$ from t",
    ),
    (
        Dialect::MySql,
        "select `a``b`, \"it\\\"s\", 'x\\'y', @v:=1, 5--1 from t # note\nwhere a <=> null on duplicate key update a=values(a), b=2 -- done",
    ),
    (
        Dialect::MySql,
        "delimiter //\ncreate procedure p() begin declare x int; set x = 1; end//\ndelimiter ;\nselect 1",
    ),
    (
        Dialect::MySql,
        "select /*! straight_join */ left(a, 2), if(a, 1, 2) from t left join u using (id) limit 5, 10",
    ),
    (
        Dialect::Sqlite,
        ".mode csv\nselect \"a\", [b c], `d`, ?1, :n, $x, @y from t where a glob '*' and b isnull",
    ),
    (
        Dialect::Oracle,
        "select /*+ FULL(t) */ q'[it's]', nq'{a}', t.a(+), &var from t, u where level < 5 and t.a = u.a(+) start with a = 1 connect by prior a = b order siblings by a minus select 1 from dual\n/\nselect sysdate from dual",
    ),
];

#[test]
fn tokens_cover_the_text() {
    for (d, text) in FIXTURES {
        let tokens = tokenize(text, *d).unwrap();
        let joined: String = tokens.iter().map(|t| &text[t.range.clone()]).collect();
        assert_eq!(joined, *text);
        assert!(
            tokens
                .windows(2)
                .all(|w| w[0].range.end == w[1].range.start)
        );
    }
}

#[test]
fn token_kinds() {
    let kinds = |text: &str, d| -> Vec<(Kind, String)> {
        tokenize(text, d)
            .unwrap()
            .into_iter()
            .filter(|t| t.kind != Kind::Space)
            .map(|t| (t.kind, text[t.range].to_owned()))
            .collect()
    };
    let one = |text: &str, d, kind| assert_eq!(kinds(text, d), [(kind, text.to_owned())], "{text}");
    use Dialect::*;
    one("'it''s'", Standard, Kind::Str);
    one("N'x'", SqlServer, Kind::Str);
    one("[a ]] b]", SqlServer, Kind::Quoted);
    one("`a``b`", MySql, Kind::Quoted);
    one("\"a\\\"b\"", MySql, Kind::Str);
    one("\"a\"\"b\"", PostgreSql, Kind::Quoted);
    one("E'a\\'b'", PostgreSql, Kind::Str);
    one("$tag$ a $ $$ b $tag$", PostgreSql, Kind::Str);
    one("q'[a']b]'", Oracle, Kind::Str);
    one("/* a /* b */ c */", PostgreSql, Kind::BlockComment);
    one("# x", MySql, Kind::LineComment);
    one("#temp", SqlServer, Kind::Word);
    for (p, d) in [
        ("@id", SqlServer),
        (":id", Oracle),
        ("$1", PostgreSql),
        ("?", Standard),
        ("@@rowcount", SqlServer),
        ("$x", Sqlite),
    ] {
        one(p, d, Kind::Param);
    }
    for n in ["1", "1.5", ".5", "1e-5", "0xFF"] {
        one(n, Standard, Kind::Number);
    }
    assert_eq!(kinds("a=-1", PostgreSql)[1].1, "=");
    assert_eq!(kinds("x::text", PostgreSql)[1].1, "::");
    assert_eq!(kinds("5--1", MySql).len(), 4);
    assert_eq!(kinds("5--1", Standard).len(), 2);
}

#[test]
fn unclosed() {
    let err = |text: &str, d| {
        let e = tokenize(text, d).unwrap_err();
        (e.line, e.column, e.message)
    };
    let (line, column, message) = err("select 'abc from t", Dialect::Standard);
    assert_eq!((line, column), (1, 8));
    assert_eq!(message, "the text that starts here has no closing quote.");
    assert_eq!(err("select\n [a", Dialect::SqlServer).0, 2);
    assert!(err("/* a", Dialect::Standard).2.contains("comment"));
    assert!(err("$a$ x", Dialect::PostgreSql).2.contains("`$a$`"));
    assert!(err("q'[x'", Dialect::Oracle).2.contains("`]'`"));
    assert_eq!(err("select N'abc", Dialect::SqlServer).1, 8);
}

#[test]
fn simple_query() {
    assert_eq!(
        fmt("select id, name from users where active = 1 and age between 18 and 65"),
        "select\n  id,\n  name\nfrom\n  users\nwhere\n  active = 1\n  and age between 18 and 65"
    );
    let before = Options {
        commas: Commas::Before,
        ..Options::default()
    };
    assert_eq!(
        format("select id, name from users", before).unwrap(),
        "select\n  id\n  , name\nfrom\n  users"
    );
}

#[test]
fn joins_and_subqueries() {
    assert_eq!(
        fmt("select * from users u join orders o on o.user_id = u.id"),
        "select\n  *\nfrom\n  users u\n  join orders o on o.user_id = u.id"
    );
    assert_eq!(
        fmt("with a as (select 1) select * from a where id in (select id from b)"),
        "with\n  a as (\n    select\n      1\n  )\nselect\n  *\nfrom\n  a\nwhere\n  id in (\n    select\n      id\n    from\n      b\n  )"
    );
    assert_eq!(
        fmt("select 1 union all select 2;select 3"),
        "select\n  1\nunion all\nselect\n  2;\n\nselect\n  3"
    );
}

#[test]
fn parentheses_and_case() {
    let short = "select\n  coalesce(a, b, 'none') as x\nfrom\n  t";
    assert_eq!(fmt(short), short);
    assert_eq!(
        fmt("select f(aaaaaaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, cccccccccccccc)"),
        "select\n  f(\n    aaaaaaaaaaaaaaaaaaaaaaaa,\n    bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,\n    cccccccccccccc\n  )"
    );
    assert_eq!(
        fmt("select case when a then b end"),
        "select\n  case when a then b end"
    );
    assert_eq!(
        fmt(
            "select case when aaaaaaaaaaaaaaaaaa = 1 then 'one' when b = 2 then 'two' else 'three' end x"
        ),
        "select\n  case\n    when aaaaaaaaaaaaaaaaaa = 1 then 'one'\n    when b = 2 then 'two'\n    else 'three'\n  end x"
    );
}

#[test]
fn comments_stay_with_their_code() {
    assert_eq!(
        fmt("-- all users\nselect id, -- the key\n name\n-- only these\nfrom users"),
        "-- all users\nselect\n  id, -- the key\n  name\n-- only these\nfrom\n  users"
    );
}

#[test]
fn keyword_case() {
    let upper = Options {
        case: Case::Upper,
        ..Options::default()
    };
    let out = format("select \"Select\", 'from  x', t.order from t", upper).unwrap();
    for part in ["SELECT", "\"Select\"", "'from  x'", "t.order", "FROM"] {
        assert!(out.contains(part), "{part}: {out}");
    }
    let lower = Options {
        case: Case::Lower,
        ..dialect(Dialect::SqlServer)
    };
    assert_eq!(
        minify("SELECT TOP 5 Id FROM Users WHERE Id = @ORDER", lower).unwrap(),
        "select top 5 Id from Users where Id= @ORDER"
    );
}

#[test]
fn dialect_syntax_is_kept() {
    let out = fmt_in(
        "create function f() returns int as $body$ select  1 $body$ language sql; select data->>'id' from t",
        Dialect::PostgreSql,
    );
    assert!(out.contains("$body$ select  1 $body$") && out.contains("data->>'id'"));
    let batch = fmt_in("select 1\nGO\nselect 2", Dialect::SqlServer);
    assert_eq!(batch, "select\n  1\nGO\n\nselect\n  2");
    assert_eq!(
        min_in("select 1\nGO\nselect 2", Dialect::SqlServer),
        "select 1\nGO\nselect 2"
    );
}

#[test]
fn every_fixture_keeps_its_tokens_and_settles() {
    for (d, text) in FIXTURES {
        let tokens = tokenize(text, *d).unwrap();
        for case in [Case::Keep, Case::Upper, Case::Lower] {
            for commas in [Commas::After, Commas::Before] {
                let o = Options {
                    dialect: *d,
                    case,
                    commas,
                    indent: Indent::Four,
                };
                let once = format(text, o).unwrap();
                assert!(same_tokens(text, &tokens, &once, *d), "{once}");
                assert_eq!(format(&once, o).unwrap(), once, "formatting twice");
                assert!(!once.contains(" \n"), "no line ends with a space: {once}");
            }
        }
    }
}

#[test]
fn minified_fixtures_keep_their_tokens() {
    let solid = |text: &str, d| -> Vec<String> {
        tokenize(text, d)
            .unwrap()
            .into_iter()
            .filter(|t| {
                let part = &text[t.range.clone()];
                t.kind != Kind::Space
                    && (!matches!(t.kind, Kind::LineComment | Kind::BlockComment)
                        || part.starts_with("/*+")
                        || part.starts_with("/*!"))
            })
            .map(|t| text[t.range].to_owned())
            .collect()
    };
    for (d, text) in FIXTURES {
        let out = min_in(text, *d);
        assert_eq!(solid(&out, *d), solid(text, *d), "{out}");
    }
}

#[test]
fn random_text_settles() {
    let parts = [
        "select",
        "from",
        "where",
        "and",
        "or",
        "(",
        ")",
        "(",
        ")",
        ",",
        ";",
        "case",
        "when",
        "then",
        "else",
        "end",
        "begin",
        "between",
        "join",
        "left",
        "on",
        "with",
        "as",
        "a",
        "t.b",
        "1",
        "'x'",
        "--c\n",
        "/*d*/",
        "\n",
        " ",
        " ",
        " ",
        "=",
        "-",
        "*",
        "union",
        "all",
        "set",
        "update",
        "values",
        "insert",
        "into",
        "order",
        "by",
        "limit",
        "declare",
        "@p",
        "\nGO\n",
        "exec",
        "merge",
        "using",
        "delete",
        "abcdefghijklmnopqrstuvwxyzabcdefghijklmnopq",
    ];
    let mut seed = 11u64;
    let mut next = |n: usize| {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    for _ in 0..4_000 {
        let mut text = String::new();
        for _ in 0..next(28) {
            text.push_str(parts[next(parts.len())]);
            if next(4) > 0 {
                text.push(' ');
            }
        }
        for d in [Dialect::Standard, Dialect::SqlServer] {
            let o = dialect(d);
            let tokens = tokenize(&text, d).unwrap();
            let once = format(&text, o).unwrap();
            assert!(same_tokens(&text, &tokens, &once, d), "{text:?}\n{once}");
            let twice = format(&once, o).unwrap();
            assert_eq!(twice, once, "{d:?} {text:?}");
        }
    }
}

#[test]
fn minifies() {
    assert_eq!(
        min_in("select id -- the key\nfrom users", Dialect::Standard),
        "select id from users"
    );
    assert!(min_in("select /*+ FULL(t) */ * from t", Dialect::Oracle).contains("/*+ FULL(t) */"));
    assert_eq!(
        min_in(
            "select a , count( * )\nfrom t\nwhere a = - 1 and b in ( 1, 2 )",
            Dialect::Standard
        ),
        "select a,count(*) from t where a= - 1 and b in (1,2)"
    );
    assert_eq!(
        min_in("select 'a'\n'b'", Dialect::Standard),
        "select 'a'\n'b'"
    );
}

#[test]
fn parentheses_without_a_partner() {
    let find = |text: &str| {
        let tokens = tokenize(text, Dialect::Standard).unwrap();
        unbalanced(text, &tokens).map(|e| (e.line, e.column))
    };
    assert_eq!(find("select (a + b from t"), Some((1, 8)));
    assert_eq!(find("select a) from (t"), Some((1, 9)));
    assert_eq!(find("select (a) from t"), None);
    assert_eq!(fmt("select (a + b from t"), "select\n  (a + b\nfrom\n  t");
}

#[test]
fn expands_profiler_output() {
    let e = expand("exec sp_executesql N'SELECT * FROM Users WHERE Id = @id AND Name = @name',N'@id int,@name nvarchar(50)',@id=5,@name=N'O''Brien'").unwrap();
    assert_eq!((e.calls, e.notes.len()), (1, 0));
    assert_eq!(
        fmt_in(&e.text, Dialect::SqlServer),
        "DECLARE @id int = 5;\nDECLARE @name nvarchar(50) = N'O''Brien';\n\nSELECT\n  *\nFROM\n  Users\nWHERE\n  Id = @id\n  AND Name = @name"
    );
}

#[test]
fn expands_types_positions_and_outputs() {
    let text = |t: &str| expand(t).unwrap().text;
    assert_eq!(
        text("EXECUTE sys.sp_executesql N'select 1',N'@price decimal(18,2),@n int',9.99,3"),
        "DECLARE @price decimal(18,2) = 9.99;\nDECLARE @n int = 3;\nselect 1"
    );
    assert_eq!(
        text(
            "exec [sys].[sp_executesql] @stmt = N'set @t = -@d', @params = N'@d int, @t int OUTPUT, @x int output', @d = -5, @t = @total output, @x = @x output"
        ),
        "DECLARE @d int = -5;\nDECLARE @t int = @total;\nset @t = -@d"
    );
    assert_eq!(
        text("exec sp_executesql N'select ''a'' -- it''s'; select 2"),
        "select 'a' -- it's\n; select 2"
    );
}

#[test]
fn expands_several_calls() {
    let e = expand("exec sp_executesql N'select @a',N'@a int',1\nexec sp_executesql N'select @a;',N'@a int',2;").unwrap();
    assert_eq!(e.calls, 2);
    assert!(
        e.notes[0].contains("`@a` is declared more than once"),
        "{:?}",
        e.notes
    );
    let out = fmt_in(&e.text, Dialect::SqlServer);
    assert_eq!(out.matches("DECLARE @a int").count(), 2, "{out}");
    assert!(!out.contains(";;"));
}

#[test]
fn keeps_calls_it_cannot_expand() {
    for (text, why) in [
        ("exec sp_executesql @sql", "in a variable"),
        (
            "exec sp_executesql N'select @a', @list, 1",
            "parameters is not a string",
        ),
        ("exec sp_executesql N'select @a', N'@a int', @b = 1", "`@b`"),
        (
            "exec sp_executesql N'select 1', N'@a int', 1, 2",
            "more values",
        ),
        ("exec sp_executesql N'select ''a', N''", "never closed"),
        ("exec sp_executesql", "could not be read"),
        ("exec @r = sp_executesql N'select 1'", "return code"),
    ] {
        let e = expand(text).unwrap();
        assert_eq!((e.text.as_str(), e.calls), (text, 0));
        assert!(e.notes[0].contains(why), "{text}: {:?}", e.notes);
    }
    let other = expand("exec dbo.other N'x'").unwrap();
    assert!(other.notes.is_empty());
}
