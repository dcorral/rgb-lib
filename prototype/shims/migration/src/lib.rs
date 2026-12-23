//! Synchronous stand-in for sea-orm-migration 2.0.4: the trait, the manager and `up`.
pub mod schema;
pub mod util;
pub use sea_orm::{self, DbErr, sea_query};
use sea_orm::{ConnectionTrait, DatabaseConnection, ExecResult, QueryResult, Statement, StatementBuilder, sea_query::*};
pub mod prelude {
    pub use crate::{MigrationName, MigrationTrait, MigratorTrait, SchemaManager};
    pub use sea_orm::{self, ConnectionTrait, DbErr, DeriveIden, DeriveMigrationName, sea_query::{self, *}};
}
pub trait MigrationName { fn name(&self) -> &str; }
pub trait MigrationTrait: MigrationName + Send + Sync {
    fn up(&self, manager: &SchemaManager) -> Result<(), DbErr>;
    fn down(&self, _manager: &SchemaManager) -> Result<(), DbErr> { Err(DbErr::Migration("down".into())) }
    fn use_transaction(&self) -> Option<bool> { None }
}
pub struct SchemaManager<'c> { conn: &'c DatabaseConnection }
macro_rules! ddl { ($($f:ident $t:ty),*) => { $(pub fn $f(&self, s: $t) -> Result<(), DbErr> { self.execute(s) })* } }
impl<'c> SchemaManager<'c> {
    pub fn execute<S: StatementBuilder>(&self, s: S) -> Result<(), DbErr> { self.conn.execute(&s).map(|_| ()) }
    pub fn exec_stmt<S: StatementBuilder>(&self, s: S) -> Result<(), DbErr> { self.execute(s) }
    pub fn get_connection(&self) -> &DatabaseConnection { self.conn }
    pub fn get_database_backend(&self) -> sea_orm::DbBackend { self.conn.get_database_backend() }
    ddl!(create_table TableCreateStatement, create_index IndexCreateStatement, alter_table TableAlterStatement, drop_table TableDropStatement, rename_table TableRenameStatement, drop_index IndexDropStatement);
}
pub struct Pending(Box<dyn MigrationTrait>);
impl Pending { pub fn name(&self) -> &str { self.0.name() } }
pub trait MigratorTrait {
    fn migrations() -> Vec<Box<dyn MigrationTrait>>;
    fn get_pending_migrations(db: &DatabaseConnection) -> Result<Vec<Pending>, DbErr> {
        db.execute_unprepared("CREATE TABLE IF NOT EXISTS \"seaql_migrations\" ( \"version\" varchar NOT NULL PRIMARY KEY, \"applied_at\" integer NOT NULL )")?;
        let rows: Vec<QueryResult> = db.query_all_raw(Statement::from_string(sea_orm::DbBackend::Sqlite, "SELECT version FROM seaql_migrations"))?;
        let done: Vec<String> = rows.iter().map(|r| r.try_get("", "version")).collect::<Result<_, _>>()?;
        Ok(Self::migrations().into_iter().filter(|m| !done.iter().any(|d| d == m.name())).map(Pending).collect())
    }
    fn up(db: &DatabaseConnection, _: Option<u32>) -> Result<(), DbErr> {
        for m in Self::get_pending_migrations(db)? {
            m.0.up(&SchemaManager { conn: db })?;
            let _: ExecResult = db.execute_unprepared(&format!("INSERT INTO seaql_migrations (version, applied_at) VALUES ('{}', unixepoch())", m.name()))?;
        }
        Ok(())
    }
}
