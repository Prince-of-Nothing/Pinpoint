#!/bin/sh
# Create the DB roles (run once at DB init): the schema migrator and one least-
# privilege role per service. The migrator owns every table and runs the migrations
# (pinpoint-migrate). The services can only read and write data: they cannot create
# or alter anything. Run db/02-grants.sql afterwards (see the Docker section in
# README.md). An existing database is moved with db/migrate-to-migrator.sql.
# Passwords are required from the environment (.env). There are no defaults:
# compose and this script refuse to run without them.
set -eu
: "${MIGRATOR_DB_PWD:?MIGRATOR_DB_PWD must be set}"
: "${AUTH_DB_PWD:?AUTH_DB_PWD must be set}"
: "${USERS_DB_PWD:?USERS_DB_PWD must be set}"
: "${LOCATIONS_DB_PWD:?LOCATIONS_DB_PWD must be set}"
: "${MESSAGES_DB_PWD:?MESSAGES_DB_PWD must be set}"
: "${DIAG_DB_PWD:?DIAG_DB_PWD must be set}"
# The passwords reach psql as variables, not as text spliced into the SQL. psql
# quotes them with :'name', so an apostrophe, a dollar sign or a backslash in a
# password cannot end a literal early or start a dollar-quoted block.
psql -v ON_ERROR_STOP=1 \
  -v migrator_pwd="$MIGRATOR_DB_PWD" \
  -v auth_pwd="$AUTH_DB_PWD" \
  -v users_pwd="$USERS_DB_PWD" \
  -v locations_pwd="$LOCATIONS_DB_PWD" \
  -v messages_pwd="$MESSAGES_DB_PWD" \
  -v diag_pwd="$DIAG_DB_PWD" \
  -U "$POSTGRES_USER" -d "$POSTGRES_DB" <<'SQL'
SELECT format('CREATE ROLE %I LOGIN', 'pinpoint_migrator')
 WHERE NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'pinpoint_migrator')
\gexec
SELECT format('ALTER ROLE %I WITH LOGIN PASSWORD %L NOCREATEDB NOCREATEROLE NOSUPERUSER', 'pinpoint_migrator', :'migrator_pwd')
\gexec

-- Create each role if it is missing, then set its password and attributes.
-- \gexec runs the generated statement; with the role present it returns no rows.
SELECT format('CREATE ROLE %I LOGIN', 'pinpoint_auth')
 WHERE NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'pinpoint_auth')
\gexec
SELECT format('ALTER ROLE %I WITH LOGIN PASSWORD %L NOCREATEDB NOCREATEROLE NOSUPERUSER', 'pinpoint_auth', :'auth_pwd')
\gexec

SELECT format('CREATE ROLE %I LOGIN', 'pinpoint_users')
 WHERE NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'pinpoint_users')
\gexec
SELECT format('ALTER ROLE %I WITH LOGIN PASSWORD %L NOCREATEDB NOCREATEROLE NOSUPERUSER', 'pinpoint_users', :'users_pwd')
\gexec

SELECT format('CREATE ROLE %I LOGIN', 'pinpoint_locations')
 WHERE NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'pinpoint_locations')
\gexec
SELECT format('ALTER ROLE %I WITH LOGIN PASSWORD %L NOCREATEDB NOCREATEROLE NOSUPERUSER', 'pinpoint_locations', :'locations_pwd')
\gexec

SELECT format('CREATE ROLE %I LOGIN', 'pinpoint_messages')
 WHERE NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'pinpoint_messages')
\gexec
SELECT format('ALTER ROLE %I WITH LOGIN PASSWORD %L NOCREATEDB NOCREATEROLE NOSUPERUSER', 'pinpoint_messages', :'messages_pwd')
\gexec

SELECT format('CREATE ROLE %I LOGIN', 'pinpoint_diag')
 WHERE NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'pinpoint_diag')
\gexec
SELECT format('ALTER ROLE %I WITH LOGIN PASSWORD %L NOCREATEDB NOCREATEROLE NOSUPERUSER', 'pinpoint_diag', :'diag_pwd')
\gexec

-- The admin role has no login and no password. Nothing logs in as it yet; M1 grants it
-- schema usage, so it must exist before the migration runs.
SELECT format('CREATE ROLE %I NOLOGIN', 'pinpoint_admin')
 WHERE NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'pinpoint_admin')
\gexec
SELECT format('ALTER ROLE %I NOLOGIN NOCREATEDB NOCREATEROLE NOSUPERUSER', 'pinpoint_admin')
\gexec

-- M1 creates the auth, app and ops schemas as the migrator, which needs CREATE on this
-- database. The database name comes from the connection, not from the script.
SELECT format('GRANT CREATE ON DATABASE %I TO pinpoint_migrator', current_database())
\gexec

-- PG15+ removed CREATE from PUBLIC on the public schema. Only the migrator may
-- create objects in it; the services get data rights and nothing else.
GRANT CREATE ON SCHEMA public TO pinpoint_migrator;
REVOKE CREATE ON SCHEMA public FROM pinpoint_auth, pinpoint_users, pinpoint_locations, pinpoint_messages, pinpoint_diag;
SQL
