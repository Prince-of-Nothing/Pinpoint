\set ON_ERROR_STOP 1
CREATE OR REPLACE FUNCTION pg_temp.expect(cond boolean, msg text) RETURNS void LANGUAGE plpgsql AS $$
BEGIN IF NOT cond THEN RAISE EXCEPTION 'ASSERT FAILED: %', msg; END IF; END $$;
SELECT pg_temp.expect(
  (SELECT count(*) FROM pg_namespace n JOIN pg_roles r ON r.oid = n.nspowner
    WHERE n.nspname IN ('auth','app','ops') AND r.rolname = 'pinpoint_migrator') = 3,
  'auth, app, ops must exist and be owned by pinpoint_migrator');
SELECT pg_temp.expect(
  (SELECT count(*) FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
    WHERE n.nspname IN ('auth','app','ops')) = 0,
  'M1 must not create any relation');
-- The usage matrix and the PUBLIC checks below are preconditions that db/02-grants.sql sets up.
-- That file runs after this migration, as the superuser. These checks fail until it has run.
CREATE TEMP TABLE expected(role text, schema_name text);
INSERT INTO expected VALUES
 ('pinpoint_auth','auth'),('pinpoint_auth','app'),('pinpoint_auth','public'),
 ('pinpoint_users','app'),('pinpoint_users','public'),
 ('pinpoint_locations','auth'),('pinpoint_locations','app'),('pinpoint_locations','public'),
 ('pinpoint_messages','auth'),('pinpoint_messages','app'),('pinpoint_messages','public'),
 ('pinpoint_diag','auth'),('pinpoint_diag','ops'),('pinpoint_diag','public'),
 ('pinpoint_admin','auth'),('pinpoint_admin','app'),('pinpoint_admin','ops'),('pinpoint_admin','public');
CREATE TEMP TABLE actual AS
  SELECT r.rolname AS role, s.schema_name
  FROM pg_roles r CROSS JOIN (VALUES ('auth'),('app'),('ops'),('public')) AS s(schema_name)
  WHERE r.rolname LIKE 'pinpoint_%' AND r.rolname <> 'pinpoint_migrator'
    AND has_schema_privilege(r.rolname, s.schema_name, 'USAGE');
SELECT pg_temp.expect(NOT EXISTS (SELECT 1 FROM expected e FULL JOIN actual a USING (role, schema_name)
   WHERE e.role IS NULL OR a.role IS NULL), 'USAGE matrix differs from the design');
SELECT pg_temp.expect(
  NOT EXISTS (SELECT 1 FROM (VALUES ('auth'),('app'),('ops'),('public')) s(n)
              WHERE has_schema_privilege('public', s.n, 'USAGE') OR has_schema_privilege('public', s.n, 'CREATE')),
  'PUBLIC must hold no USAGE or CREATE on auth, app, ops or public');
SELECT pg_temp.expect(
  NOT EXISTS (SELECT 1 FROM (VALUES ('auth'),('app'),('ops'),('public')) s(n), (VALUES ('pinpoint_auth'),('pinpoint_users'),('pinpoint_locations'),('pinpoint_messages'),('pinpoint_diag'),('pinpoint_admin')) r(role)
              WHERE has_schema_privilege(r.role, s.n, 'CREATE')),
  'runtime roles must not hold CREATE on any schema');
SET ROLE pinpoint_auth;
SELECT count(*) FROM public.pinpoint_schema_migrations;
RESET ROLE;
SELECT pg_temp.expect(NOT has_schema_privilege('pinpoint_users','auth','USAGE'), 'users must not reach auth');
-- idempotency: the UP block is re-run as a separate step
SELECT pg_temp.expect(
  (SELECT count(*) FROM pg_namespace WHERE nspname IN ('auth','app','ops')) = 3, 'second run changed schema count');
\echo ALL M1 ASSERTIONS PASSED
