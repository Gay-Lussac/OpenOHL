# Deploying a network's server

*Built 2026-11-20 (ADR-0013, phase 13), in active development, not
approved yet.* How a network's server — PostgreSQL with PostGIS, the
network's server (`ohl network serve`) and its backups — is run for real
use. New to it? [A network from nothing to the first
merge](first-network.md) goes through it once, on one computer. Its admins run it from [OHL-Server](ohl-server.md), the admin app,
connected to the server (the server never needs the app to run). **Nothing here is needed for the desktop applications**, nor for a
project file's own server (File › Host this project).

Two ways, the operator's IT decides:

- **Docker Compose** with the files in
  [`deploy/compose/`](https://github.com/Gay-Lussac/OpenOHL/tree/main/deploy/compose)
  (below);
- **plain programs**: PostgreSQL 17 with PostGIS 3 installed as the IT
  department runs databases, and `ohl` run as a service (systemd or the
  like) with the same commands and settings as the Compose file's.

## With Docker Compose

The files: `compose.yaml` (three services), `Dockerfile` (the `ohl`
program on PostgreSQL 17's image, for `pg_dump` and `pg_restore`),
`db-start.sh` (looks at the passwords before the database starts),
`initdb/20-ohl.sh` (the network's database and its role), `backup-loop.sh`
(the backup job) and `secrets.example/` (**fake** secrets: copy and
replace them).

| Service | What it is | Health |
|---|---|---|
| `db` | PostgreSQL 17 with PostGIS 3.5. The network's database `network` belongs to the role `ohl` — no superuser, no new databases or roles; PostGIS is made once by the superuser. Its port is not published: only the server and the backup job reach it. Volume `db-data`. | `pg_isready` |
| `server` | `ohl network serve` on QUIC (UDP 4433, published). Its personal invitations' key in the volume `server-state` (`--keys`), its counters written every half second (`--stats`). | the counters' file newer than 2 minutes |
| `backup` | `ohl network backup` every 6 hours into the volume `backups` (`ohl-YYYYMMDD-HHMMSS/`), the newest 28 kept. Runs beside the server: nothing waits. | a backup newer than a day |

First start:

```sh
cd deploy/compose
cp -r secrets.example secrets          # then put real passwords in secrets/*.txt
docker compose build
docker compose up -d db
docker compose run --rm server network init --user admin          # makes the network
docker compose run --rm server network rights bootstrap --user admin
docker compose run --rm -v /path/to/lines:/lines server \
    network import /lines/L001.ohl /lines/L002.ohl --user admin
```

Then edit the server's `command` in `compose.yaml`: `--advertise` with
the name users reach the server by, `--invite admin` for the first admin's
invitation to be printed (`--invite-days N`: how long it is valid), and start it:

```sh
docker compose up -d
docker compose logs server                                        # the admin's invitation
```

The admin connects with it in [OHL-Server](ohl-server.md#connect-mode) and
invites the others there; take `--invite admin` out again then (the log keeps
what it printed). In the same `command` go the OIDC settings
if the organisation signs in that way (below). `secrets/` is never
committed (`.gitignore`).

**Secrets.** Passwords are only in files given as Compose secrets
(`/run/secrets/…`): PostgreSQL's image reads `POSTGRES_PASSWORD_FILE`,
`ohl` reads `OHL_DATABASE_PASSWORD_FILE`. Never on a command line (every
user of the computer sees those) nor in `compose.yaml`. The invitations'
key and the server's certificate (`server-key` and `server-key.tls` in
`server-state`) are secrets too: whoever holds the first can make any user's
invitation, whoever holds the second can pass for the server. Every invitation
names the certificate: keep both files, with the backups' care — a server
without them is another server, and everybody is to be invited again. The database does not start with the example's
passwords (public, as the files are) or an empty one: `docker compose logs
db` says which file to change. A password is set when the database is
made; to change it later, change the file and the role in the database:
`docker compose exec db psql -U postgres -c '\password ohl'`.

**TLS to the database.** In the Compose file the database is on the
private network of the services (`OHL_DATABASE_SSLMODE: disable`, said
explicitly). A database on another host is reached with TLS only: give
`sslmode=verify-full sslrootcert=/run/secrets/db-ca.pem` (or
`OHL_DATABASE_SSLMODE=verify-full` and `OHL_DATABASE_CA`); without it
`ohl` refuses a host that is not its own computer.

## Sign-in with the organisation's accounts (OIDC)

An option; personal invitations stay the default and keep working.

1. Register the server as a client at the identity provider: its client
   id is the **audience** (`ohl-server` for example); the provider's
   **issuer** is the URL it names itself by
   (`https://id.example.org/realms/grid`).
2. Start the server with `--oidc-issuer ISSUER --oidc-audience ID`. The
   provider's keys come from its discovery document over HTTPS (its CA
   with `--oidc-ca FILE` if it is the organisation's own); without access
   to it, give them as a file (`--oidc-jwks-file`).
3. Map each person's subject (the ID token's `sub`) to a network user:
   `ohl network rights map-identity --issuer ISSUER --subject SUB --to NAME
   --user ADMIN`. An unmapped subject is refused.

The server checks each token's signature (asymmetric keys only), issuer,
audience and times (issued within the last hour, not expired).
OHL-Design's **Connect to…** window (2026-11-20) and the **web
viewer's** "Sign in with your organisation" (2026-11-21) both sign in
with the authorization code flow and PKCE, as the same client (the
audience), in the user's own browser — built, in active development.

**What the identity provider must allow** for the client (a *public*
client: no secret; PKCE with S256):

| For | Allow | Example (Keycloak's words) |
|---|---|---|
| OHL-Design | the loopback redirect on any port: `http://127.0.0.1:*/callback` (RFC 8252) | *Valid redirect URIs* `http://127.0.0.1/*` |
| The web viewer | the page's own address as a redirect, exactly as users open it, with the slash: `https://HOST:PORT/` (the address `ohl network serve --web` prints; the host name users type, not another name of the same machine) | *Valid redirect URIs* `https://ohl.example.org:8443/` |
| The web viewer | the page's origin on the provider's **discovery document and token endpoint** (CORS: `Access-Control-Allow-Origin: https://HOST:PORT`), since the page reads the one and exchanges the code at the other | *Web origins* `https://ohl.example.org:8443` |

The page's own security policy (`connect-src`) names the provider's
origin — the scheme, host and port of `--oidc-issuer`, taken from the
server's configuration only. A provider whose token endpoint is on
another address than its issuer cannot be reached from the page (it says
so); its users sign in with OHL-Design or join with their invitation.

## Backups and restores

- **Backups**: `ohl network backup --out DIR --user ADMIN` (the backup
  job does it). A backup is a folder: `network.dump` (PostgreSQL's own
  format, restorable with `pg_restore` alone) and `manifest.json` (the
  schema, the time of the data, the dump's SHA-256, a hash of each line).
  **Copy the backups off the host** (another site): a volume on the same
  disk is not a backup.
- **Restore drill**: restore a backup into a new, empty database now and
  then. PostgreSQL's administrator makes it as the network's own was made
  (`CREATE DATABASE drill OWNER ohl;`, then in it `CREATE EXTENSION
  postgis;`), then `ohl network restore DIR --database "…dbname=drill…"
  --user ADMIN` as the network's own role: it checks every line and the
  network's own tables against the manifest and fails, naming what
  differs, if anything does. The same command restores for real. A backup
  leaves out PostGIS's own list of coordinate systems (`spatial_ref_sys`),
  which comes with PostGIS; a system you added to that table yourself is
  to be added again.
- **Upgrades**: an `ohl` of a newer network schema refuses to start on an
  older database unless a backup newer than `backup_max_age_hours` (24 by
  default; `ohl network setting backup_max_age_hours 48 --user ADMIN`)
  is recorded. Stop the server, make a backup (or check the job's last
  one), then `ohl network migrate --user ADMIN` and start the new server.
  `--i-have-a-backup` migrates without one recorded (a base backup made
  another way); it is in the audit. Update the server and the applications
  together: an application from before 2026-12-31, joined to a project that a
  newer OHL-Design hosts or `ohl serve` serves, repeats each commit on its copy.
  It cannot repeat one that records only a route's library release: it says
  *disconnected … nothing to commit*, takes no edit, and has to join again.

PostgreSQL's own base backups and WAL archiving (point-in-time recovery)
work beside these; they are the IT department's.

**From the admin app** (2026-11-28, [OHL-Server](ohl-server.md#operations),
in active development): start the server with `--backup-dir FOLDER` (a
folder the server's account may write; copy it off the host as above)
and, for the full restore drill, `--drill-database "…dbname=drill…"` (an
empty database — never the network's own, refused). Operations ›
Backups then makes a backup in a new folder of it and drills one; a
drill without a drill database checks the dump against its manifest
only. Both run beside the serving server, one at a time, audited. The
server's settings, sessions and log are on the same page; migrations
stay the start of a newer server (above).

**A terrain background** (built 2026-12-27, in active development, not
approved yet): aerial photos and heights of the network's area, made on
the server's computer from files on its disk into one file beside the
database, never in the backups:
[The terrain background](server-background.md).

## Running it without Docker

The same pieces, on a computer with PostgreSQL 17 and PostGIS 3, an account
`ohl` of the system for the server, and the programs `ohl`, `pg_dump` and
`pg_restore` (`OHL_PG_BIN` names their folder when it is not in the `PATH`).

1. **The database**, once, as PostgreSQL's administrator: the four lines of
   [The database](first-network.md#the-database).
2. **The server's folder**, private to its account, with the password in it:

   ```sh
   install -d -m 700 -o ohl /var/lib/ohl /var/lib/ohl/backups
   install -m 600 -o ohl db-password.txt /var/lib/ohl/db-password
   ```

3. **The network and its first admin**, as the account `ohl`:

   ```sh
   export OHL_DATABASE_URL="host=127.0.0.1 dbname=network user=ohl"
   export OHL_DATABASE_PASSWORD_FILE=/var/lib/ohl/db-password
   ohl network init --user ana
   ohl network rights bootstrap --user ana
   ```

   `init` is for a new network: it also locks the library kinds a computation
   reads. `migrate` brings an existing one forward. `serve` never makes one.
4. **The server**, first by hand:

   ```sh
   ohl network serve --bind 0.0.0.0:4433 --advertise ohl.example.org \
       --keys /var/lib/ohl/server-key --backup-dir /var/lib/ohl/backups \
       --invite ana
   ```

   It prints the admin's invitation, to connect with in
   [OHL-Server](ohl-server.md#connect-mode); the rest is done there
   ([Getting started](first-network.md#getting-started)). UDP port 4433 must be
   open to the users' computers.
5. **As a service**, the same command without `--invite`. With systemd,
   `/etc/systemd/system/ohl-network.service`:

   ```ini
   [Unit]
   Description=OpenOHL network server
   After=network-online.target postgresql.service

   [Service]
   User=ohl
   Environment="OHL_DATABASE_URL=host=127.0.0.1 dbname=network user=ohl"
   Environment=OHL_DATABASE_PASSWORD_FILE=/var/lib/ohl/db-password
   ExecStart=/usr/local/bin/ohl network serve --bind 0.0.0.0:4433 \
       --advertise ohl.example.org --keys /var/lib/ohl/server-key \
       --backup-dir /var/lib/ohl/backups
   Restart=on-failure

   [Install]
   WantedBy=multi-user.target
   ```

   With a [terrain background](server-background.md), add
   `--background /var/lib/ohl/country.ohlbg`: the file is only read, and need
   not be in the backups.
6. **The backups**, every few hours by a timer, each into a new folder:
   `ohl network backup --out /var/lib/ohl/backups/ohl-$(date -u +%Y%m%d-%H%M%S)
   --user ana`, with the same two variables. Copy them to another computer, and
   `/var/lib/ohl/server-key` with its `.tls` file to a safe place.

Steps 1 to 4 and a backup restored by the role `ohl` were gone through on macOS
on 2026-12-26, from one user's own folder (no account `ohl` of the system); the
service file and the Compose files were read again, not run.

[The commands](network-commands.md) ·
[the security review](../development/server-security-review.md) ·
[the database for developers](../development/postgresql.md)
