//! diesel's description of the tables matches the migrations.

mod support;

use diesel::QueryableByName;
use diesel::sql_types::Text;
use diesel_async::RunQueryDsl;

#[derive(QueryableByName)]
struct Column {
    #[diesel(sql_type = Text)]
    described: String,
}

#[tokio::test(flavor = "multi_thread")]
async fn every_described_column_exists_with_its_type() {
    let app = support::TestApp::start().await;
    let rows: Vec<Column> = diesel::sql_query(
        "SELECT table_name || '.' || column_name || ' ' ||
                CASE udt_name WHEN 'int4' THEN 'Int4' WHEN '_uuid' THEN 'Array<Uuid>' ELSE initcap(udt_name) END ||
                CASE is_nullable WHEN 'YES' THEN '?' ELSE '' END AS described
           FROM information_schema.columns WHERE table_schema = current_schema()",
    )
    .load(&mut app.db().await)
    .await
    .unwrap();
    let real: Vec<&str> = rows.iter().map(|row| row.described.as_str()).collect();

    let mut table = "";
    let mut checked = 0;
    for line in include_str!("../src/schema.rs").lines().map(str::trim) {
        if let Some((name, _)) = line.split_once(" (").filter(|_| line.ends_with(") {")) {
            table = name;
        } else if let Some((column, kind)) = line.trim_end_matches(',').split_once(" -> ")
            && !line.starts_with("diesel::")
        {
            let (kind, optional) = match kind.strip_prefix("Nullable<") {
                Some(inner) => (inner.trim_end_matches('>'), "?"),
                None => (kind, ""),
            };
            let expected = format!("{table}.{column} {kind}{optional}");
            assert!(
                real.contains(&expected.as_str()),
                "{expected} is not in {real:?}"
            );
            checked += 1;
        }
    }
    assert!(checked > 40, "read only {checked} columns");
}
