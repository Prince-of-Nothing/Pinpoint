-- One-time move for a database created before the pinpoint_migrator role existed.
--
-- Run as the superuser, after the role exists (db/init/01-roles.sh creates it on a new
-- database; on an old one, create it first with a password from .env):
--   CREATE ROLE pinpoint_migrator LOGIN PASSWORD '<MIGRATOR_DB_PWD>' NOCREATEDB NOCREATEROLE NOSUPERUSER;
--   docker exec -i pinpoint-db psql -v ON_ERROR_STOP=1 -U pinpoint -d pinpoint < db/migrate-to-migrator.sql
--
-- Effect: the migrator owns every table, sequence, view and index in public, so
-- pinpoint-migrate can change the schema. The service roles lose CREATE on the
-- schema. Their data rights come from db/02-grants.sql, which stays as it is.
-- Safe to run twice.

DO $$
DECLARE
    obj record;
BEGIN
    FOR obj IN
        SELECT c.relname, c.relkind
          FROM pg_class c
          JOIN pg_namespace n ON n.oid = c.relnamespace
         WHERE n.nspname = 'public'
           AND c.relkind IN ('r', 'p', 'S', 'v', 'm')
    LOOP
        IF obj.relkind IN ('r', 'p') THEN
            EXECUTE format('ALTER TABLE public.%I OWNER TO pinpoint_migrator', obj.relname);
        ELSIF obj.relkind = 'S' THEN
            EXECUTE format('ALTER SEQUENCE public.%I OWNER TO pinpoint_migrator', obj.relname);
        ELSIF obj.relkind = 'v' THEN
            EXECUTE format('ALTER VIEW public.%I OWNER TO pinpoint_migrator', obj.relname);
        ELSIF obj.relkind = 'm' THEN
            EXECUTE format('ALTER MATERIALIZED VIEW public.%I OWNER TO pinpoint_migrator', obj.relname);
        END IF;
    END LOOP;
END
$$;

GRANT CREATE ON SCHEMA public TO pinpoint_migrator;
REVOKE CREATE ON SCHEMA public FROM pinpoint_auth, pinpoint_users, pinpoint_locations, pinpoint_messages, pinpoint_diag;
