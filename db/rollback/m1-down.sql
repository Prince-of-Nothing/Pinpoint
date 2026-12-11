-- M1 rollback, all or nothing. Drops only empty schemas: DROP SCHEMA without CASCADE refuses if anything is inside.
-- It does not re-grant PUBLIC on public. That revoke is the security fix, so it stays.
BEGIN;
REVOKE USAGE ON SCHEMA auth, app, ops FROM pinpoint_auth, pinpoint_users, pinpoint_locations,
                                            pinpoint_messages, pinpoint_diag, pinpoint_admin;
DROP SCHEMA IF EXISTS ops;
DROP SCHEMA IF EXISTS app;
DROP SCHEMA IF EXISTS auth;
-- Forget the version record, so M1 is pending again and the next migrator run applies it.
DELETE FROM pinpoint_schema_migrations WHERE version = 26;
COMMIT;
