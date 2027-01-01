# Security review of the network server (phase 13, 2026-11-20)

*In active development, not approved yet* ([ADR-0013](../adr/0013-country-server.md),
[decision log](decisions.md#2026-11-20-country-server-phase-13)). The
country server's server (`ohl network serve`, `crates/ohl-server`
`network*.rs`, `server.rs`, `web.rs`, `stream.rs`) and its database
(`crates/ohl-store-pg`) reviewed before real data goes in, as the ADR
asks. It follows the review of 2026-10-26 (the file server: invitations,
a failing job, locks, settings, names — `security_tests.rs`), whose
fixes hold for both servers and are not repeated here.

**Who the attacker is.** (a) Anyone who can reach the server's port
(QUIC over UDP, and the web client's TCP port if served) without an
invitation; (b) a user of the network — someone with a personal
invitation or a sign-in mapped by an admin — trying to see what their
rights hide, or to stop the others; (c) someone reading what the
server leaves behind (logs, temporary files, backups). The database's
administrators and whoever holds its credentials are trusted: they can
read every row anyway.

**Severity**: high — one user (or nobody) can stop everyone or read what
is hidden; medium — a user can slow everyone markedly or hold memory;
low — a weakness needing another one, or a small effect. Each finding:
the fix and its test (`crates/ohl-server/src/hardening_tests.rs` unless
said), or "accepted" with the reason.

## Findings

| # | Finding | Severity | Fix | Test |
|---|---|---|---|---|
| S1 | **Long work on the authority.** A check on a working set (a whole route's clearances: 9.6 s on the synthetic country), an export or a bundle brought back ran on the authority thread as soon as asked: every edit of every user waited behind it, and a user per connection could ask again at once (four users: about 40 s without an edit) | High | Checks, exports and bundles **wait in a queue** and run only when no other job waits — every command, interest and join already there goes first, and one arriving while one runs goes before the next; **one per user** waiting, **at most `--max-heavy-queue`** (4) in all, more refused with "the server is busy … try again in a minute". Their parameters are checked before they wait (S2). **Phase 14**: with many users editing at once the queue of commands is never empty, so long work that may start and has waited 2 s starts anyway between two jobs (at most one such start every 2 s): on main's code forty editors kept every check and export waiting for as long as they edited | `long_work_waits_behind_the_commands`, `overdue_long_work_starts_between_jobs` (the authority's loop: commands first, a command arriving during one long work before the next), `long_work_queue_limits`, `tiles_lists_checks_and_queue_bounded` (a full queue refuses) |
| S1b | One long work, once started, still holds the authority for its length | Medium | **Fixed for checks and exports** (decided 2026-11-20: phase 10's question 1, phase 12's question 6): a check runs on the checks' worker from a snapshot (phase 13), an offline export is decided on the authority and written on the exports' thread (phase 14) — the authority holds only the snapshot or the decision (a few hundred milliseconds on a large working set). A bundle brought back still runs on the authority (one command on a new branch, seconds at most) | `checks_on_the_worker_as_on_the_authority`, `exports_on_their_thread_as_on_the_authority` |
| S2 | **A check's reach from the client.** The field's distance (`1e9` m: the whole country pulled in), the clearance rules' distances (a rule of 50 km), the structures of a check of loads (any number), the rules' text (64 MB) were taken as sent | Medium | The field distance more than 0 and at most 2 000 m, the current and limit finite; the rules' text at most 256 KB; at most 10 000 structures — refused before the check waits. A check reads at most **10 km around its working set** (a plugin's largest declared reach): an area asked beyond it reads nothing more and the check is refused at once after, saying so (the server's neighbourhood, no engine change) | `tiles_lists_checks_and_queue_bounded` (each refusal; rules of 50 km: "more than 10000 m"); the property test sends both every round |
| S3 | **Tiles made per second.** A client could ask 256 new tiles four times a second (the interest's pace): 1 024 tile packages a second for the packager threads, whose queue had no bound; a tile dropped from the interest was still made | Medium | Each client **64 new tiles a second (256 at once)** (`--tiles-per-second`), tiles kept already free; the server makes **at most 1 024 tiles at once** for everyone; tiles over either are not made then, a notice says to ask again. A tile already queued is made once for all who wait (as before). Accepted: a tile dropped meanwhile is still made (its cost is bounded by the budgets) | `tiles_lists_checks_and_queue_bounded` (a budget of 3: at most 3 tiles, the notice) |
| S4 | **Lists in messages** bounded only by the message's size: an interest's routes, a working set's picks, the working sets one user saves | Low | At most 4 096 routes a client follows, 256 picks a working set (joins, picks, checks, exports, saves), 200 saved working sets a user. Accepted: a replica's `hold` list (one hash per object it holds) is bounded by the message size; the server compares it in one pass | `tiles_lists_checks_and_queue_bounded` (5 000 routes, 300 picks) |
| S5 | **Message size.** Every joined connection may send messages of 64 MB (a bundle needs that); 256 connections could make the server read 16 GB at once | Medium | Messages over 1 MB take their size from **one budget of 256 MB** for the whole server before they are read (a message waits for its share 30 s at most, then its connection is closed); web clients, viewers who send no bundles, are limited to **8 MB** a message after their join (16 KB before, as before). Messages are still read as they arrive, never allocated from the length announced (2026-10-26, M4) | `large_messages_share_a_budget` |
| S6 | **IPv6 per address.** The limits per address (connections not joined, joins a minute, the wait after wrong codes) counted each IPv6 address apart: one host holds a whole /64 | Low | IPv6 addresses count by their **/64**; an IPv4 address mapped into IPv6 as the IPv4 address | `ipv6_counted_by_its_64` |
| S7 | **Personal invitations never expire** and could be withdrawn only by disabling the user or replacing the server's key file (every user's invitation then) | Medium | **Reissue** (`ohl network rights reissue-invitation NAME`, network admins, audited; schema 7: each user's generation): every older invitation of that user refused, the user let go if connected. **An end**: `serve --invite-days N` gives invitations valid to the end of a day (UTC). Both are in the code (`G.UNTIL.MAC`, the MAC over the name, generation and end: neither can be changed without the key); the invitations given before stay valid until reissued. A refusal of a valid but withdrawn or expired code says so (in the audit); a wrong code says only "wrong access code" | `personal_codes_reissued_and_expiring`, `invitations_reissued_and_expiring_on_a_network` |
| S8 | **Replay and brute force of access codes** | — | Accepted: a code is a 128-bit secret sent only inside TLS 1.3 (QUIC; the server pinned by its fingerprint, HTTPS for the web client), so a replay needs the code itself; guessing is bounded by the waits after wrong codes (1 s doubling to 300 s per address, by /64 since S6) and 12 joins a minute per address. An OIDC ID token is a bearer token too: taken only fresh (issued within an hour, not expired, a minute of leeway) and only inside TLS | `security_tests.rs` (2026-10-26), S6, `oidc::tests` |
| S9 | **Rights on the messages of phases 10–12**: `check`, `export_working_set`, `import_bundle`, `create_working_set_branch` | — | Reviewed, no finding: a check needs see on its working set and pulls in hidden neighbours only counted (never named nor placed); an export needs see on the working set's routes, edit on something of each and export on each of its objects, and leaves out what its user may not see; a bundle is brought back by its exporter only, on a new branch, decided by the user's rights as they are now; a branch over a working set needs edit on its routes. Every refusal is sanitised (no hidden id). The property test now also signs in with an OIDC token every other round and sends refused checks | `property_no_message_holds_a_hidden_id_or_place` (extended), the phase tests |
| S10 | **SQL built from user input** | — | None found. Every statement with a user's value is prepared with parameters. Statements built at run time take only: savepoint names (`step_name`: letters, digits, `_`), table names from the catalogue quoted by PostgreSQL (`quote_ident`: the backups' hashes), constants (`REQUEST_SELECT`), a project file's own table names (constants, the import). The connection string is parsed into its settings, never put into SQL | reviewed; `connect::tests` |
| S11 | **Paths from clients.** The temporary copies of a model, a working set's replica and an offline export were named with the model's code (checked against the network's models before, but a path built of a client's words, and a path that existed already was named in the refusal) | Low | Every temporary file is named by the server's own words and a random part (`copy-…`, `ws-…`, `offline-…`), in its private folder (0700). Bundles hold no path (revisions, trees and blobs by hash; library files refused offline); a library file's name is checked before any is written (`safe_file_name`). A backup's manifest naming another dump than `network.dump` is refused. The command line's `--out` files are the admin's own and must not exist | `backup_and_the_restore_drill` (a manifest naming `../../etc/passwd`), reviewed |
| S12 | **Logs and secrets.** The server's options printed with `{:?}` would show the database's connection string (with its password); a password on the command line is seen by every user of the computer (`ps`) | Low | The options' and the connection's `Debug` leave the connection string and password out; the password may come from `OHL_DATABASE_PASSWORD_FILE` (a Compose secret); the PostgreSQL tools get it and the TLS settings in their environment, never on their command line; ID tokens are never logged nor stored (the audit names the issuer and subject); the invitations the server prints go to its own terminal (by design). Accepted: the server's log (stderr) is the operators' — it names users, models and object ids (a refused command's reason), never a code, token or password | `connect::tests::the_password_never_shown_nor_given_on_a_command_line` |
| S13 | **The database on another host without TLS** | Medium | Connections to a host that is not this computer need TLS unless `sslmode=disable` is said (`require`, `verify-ca`, `verify-full` with an own CA in `sslrootcert`; rustls); refused otherwise, saying how | `connect::tests`, `tls_to_the_database` (`ohl-store-pg`) |
| S14 | **A schema migration without a backup** | Medium | Refused unless a backup newer than the network's `backup_max_age_hours` (24) is recorded, or `ohl network migrate --i-have-a-backup` (audited) | `migrations_wait_for_a_recent_backup` (`ohl-store-pg`) |
| S15 | **The server's role in the database**: the examples used the cluster's superuser | Low | The Compose files make a role `ohl` without superuser, owner of the network's database only, PostGIS made once by the superuser; a restore by that role skips PostGIS's comment (`--no-comments`). Accepted: the server's role owns its tables (it makes them by migrating) — a role per task (migrations, the server, backups) is a later step | `compose_files_hold_together` (`ohl-cli`) |

## What was checked and holds

- **A slow client**: the server never waits for one. Its own queue (the
  authority's `try_send`) or the broadcasts' (8 192) full, it is let go
  with a notice and joins again (catching up from its position); the
  others are not held (2026-10-26 and phase 5).
- **The pace of a connection**: presence 10 a second, locks 20,
  interests, catch-ups and working-set requests 4 a second (bursts of 8),
  the users' list broadcast at most every 100 ms.
- **Joining**: only the network's users, with their personal invitation
  or a sign-in mapped by a network admin (the general invitation admits
  nobody on a network, since phase 7); one connection per user; a user
  disabled or whose rights, invitation or groups change is let go.
- **The web client**: the same origin only for its WebSocket, the code in
  the link's fragment (never sent in a request), 16 KB before the join.
- **A job failing inside the authority** is refused to its client, the
  network read again, the server goes on (2026-10-26, M2).

## OIDC sign-in, as reviewed

`crates/ohl-server/src/oidc.rs`, with `jsonwebtoken` (the token's checks)
and `ureq` (HTTPS): the signature with the provider's keys (asymmetric
algorithms only: RS*, PS*, ES256, ES384, EdDSA — never HS* or `none`; a
key that is a shared secret refused; the key's algorithm, if it says one,
the token's), the issuer exactly, the audience (the client id), `exp`,
`nbf`, `iat` (not in the future, not older than an hour), a subject; a
token whose header names an extension that must be understood (`crit`) is
refused (since 2026-12-16). Each of these has a test of its own, and so
has each algorithm taken. The
keys from the provider's discovery document (its `issuer` must be the one
configured), over HTTPS only, the provider's CA or the Mozilla roots, no
redirect, 1 MB and 10 s at most; kept an hour, fetched again for an
unknown key at most every 30 s. The check runs off the authority (the
fetch may take a moment); a bad token makes the address wait as a wrong
code does. The subject signs in only as the user a network admin mapped
it to.

## The sign-in window's side (2026-11-20)

`crates/ohl-server/src/sign_in.rs` (the client's side, used by
OHL-Design's Connect to… window) and the server's answer to
`sign_in_options`:

- **What the server says before a join**: whether it takes OIDC
  sign-ins, with its provider's issuer and the client id, both public
  (they are in the provider's own sign-in page); and since 2026-12-26
  whether it is a project's or a network's server. The kind only: no name
  of a project, a line or a network, nothing about users. The question
  costs the address its pending slot like a hello, answered once, then
  the connection goes. The question itself carries neither the user name
  nor the access code; OHL-Design asks only the server of the invitation
  given, once it stands complete.
- **The authorization code flow with PKCE** (S256, a 64-character
  verifier from the system's random source), a `state` and a `nonce` of
  32 random characters each, checked; the redirect on the loopback
  (`http://127.0.0.1:PORT/callback`, RFC 8252), a port for each sign-in,
  listening on 127.0.0.1 only, closed after it, at most 5 minutes, any
  other path answered 404, 16 KB of request read at most; the provider's
  endpoints from its discovery document (its `issuer` the one the server
  names), over HTTPS only (plain HTTP only to this computer: tests), no
  redirect followed, 10 s and 1 MB at most. The ID token's claims looked
  at (issuer, audience, nonce) before it is used; its signature and
  times are the server's to check, as before.
- **No password in OHL-Design**, and **tokens in memory only** — no
  keychain is used in the code base, so none is used here: never written,
  never logged (`SignedIn`'s `Debug` names no token, tested), gone when
  OHL-Design closes. A refresh token, when given, renews the ID token for
  joining again (after 50 minutes, a server taking tokens issued within
  the hour).
- **Accepted**: a program on the same computer could connect to the
  loopback port during a sign-in; without the `state` its answer is
  refused, and the code is useless without the verifier (PKCE).

## The web viewer's sign-in (2026-11-21)

`crates/ohl-server/web/signin.js`, `app.js` and the page's headers in
`web.rs` (the web viewer's "Sign in with your organisation"):

- **The page's Content-Security-Policy** gains the identity provider's
  origin in `connect-src` (beside `'self'` and the page's own `wss://`):
  the scheme, host and port of the **server's configured issuer**
  (`--oidc-issuer`), never of the request — a `Host` or `Origin` header
  changes nothing (tested) — and only for HTTPS (plain HTTP only to this
  computer: tests) and a plain host name (`web::provider_origin`; an
  issuer with other characters adds nothing, and the page then cannot
  reach the provider). Nothing else of the policy changes: scripts,
  styles and images still from the page only, no frames, no forms, no
  base. A provider whose token endpoint is on another origin than its
  issuer is not added (the page says so): **accepted**, a narrower
  policy over providers that split their endpoints.
- **The redirect URI** is the page's own address, `https://HOST:PORT/`,
  exactly; the provider must allow it (and the page's origin on its
  discovery document and token endpoint: CORS). The code comes back in
  the query of `/`, which the server answers with the page (it reads no
  query); the page takes it out of the address bar and the tab's history
  at once (`history.replaceState`); `Referrer-Policy: no-referrer` and
  `Cache-Control: no-store` as for every file. PKCE (S256, a 64-character
  verifier from `crypto.getRandomValues`), a `state` and a `nonce` of 32
  characters, checked; a sign-in older than 10 minutes refused; the ID
  token's issuer, audience and nonce looked at before it is used (its
  signature and times are the server's to check, as before).
- **Where the tokens are**: in the page's memory only (a variable of the
  page's script) — never in `localStorage`, `sessionStorage`, cookies or
  the address; gone when the tab closes or reloads. Only the one-time
  values of the sign-in under way (verifier, state, nonce, the token
  endpoint, the user name typed — no token) are kept in the tab's
  `sessionStorage` while the tab is on the provider's page, removed as
  soon as it is back (tested in Node.js with the page's own script against
  the fake provider). **Accepted**: script running in the page (an XSS)
  could read the tokens in memory, as it could the access code; the
  page's policy allows scripts from the page only, and the page writes
  what the server sends as text, never as HTML.
- The join carries the ID token over the page's WebSocket (TLS), as
  OHL-Design's; the server's checks and limits are unchanged (S8).

## The admin messages (2026-11-28)

*In active development, not approved yet.* OHL-Server's admin messages
(`ClientMsg::Admin`, `crates/ohl-server/src/admin.rs` and
`network_admin.rs`; tests `admin_tests.rs` and the app's own) reviewed
against the same attackers. Each message is asked on a joined
connection only (an invitation or a mapped sign-in: nothing before the
join), paced (8 a second, 32 at once, per connection; more are refused
with "slow down"), and refused on a connection seeing as another user.

| Message | Who may | Audited | What it could leak or do, and why it does not |
|---|---|---|---|
| `overview` | anyone managing rights somewhere, or maintaining a library; full to network admins | refusals | others get the program, the uptime and counts of the lines they see — no user names, no backup times |
| `sessions` | network admins | refusals | who is connected and what they follow — network admins see it anyway (the audit) |
| `disconnect` | network admins | yes (who, the connection, the reason) | a reason is required; one's own connection refused; the user may join again (disabling them is a rights change) |
| `log` | network admins | refusals | the server's own log lines (the newest 4000, each cut at 2000 characters): the server never logs a secret — no access code, token, password or connection string (checked: every `log` call) |
| `backups`, `backup_now`, `restore_drill` | network admins | yes (start, and the backup's own record) | the backup folder is the server's start option, never a client's path; a drill names a folder of it by name only (no `/`, `\`, leading `.`, control characters: refused, tested with `../`); a drill database equal to the network's own is refused; one long work at a time, off the authority (the server keeps serving) |
| `settings` | network admins | refusals | the database by host and name only — the password and the drill database's string never sent (tested) |
| `rights` | anyone managing rights somewhere, or maintaining a library | refusals | users, groups and roles are listed to every manager (an assignment names them); assignments only where the asker manages (`UserRights::manages`), all to network admins (tested with a line admin) |
| `change` | the rights' one function decides (`Network::rights_command`) | yes (in the same transaction, before and after) | nothing new: the command line's checks; the server reads the rights again at once (clients whose rights changed are let go) |
| `preview` | anyone managing rights somewhere, or maintaining a library | no (nothing saved) | worked out on a copy of the rights the asker could list anyway; names only users (no objects); a change the asker may not save says so |
| `invite`, `reissue` | network admins | yes (`admin.invite`, `admin.reissue_invitation`, and the user added) | the access code goes only to the network admin who asked, over the connection's TLS; the app shows it once and keeps it in memory only; days 1–3650 |
| `see_as` | anyone managing rights somewhere, or maintaining a library | yes | what both the asker and the user may see (`UserRights::and`), as the join's see-as |
| `map`, `structures`, `route_structures` | anyone managing rights somewhere, or maintaining a library | no | only routes and structures the asker may see (the rights' one function per object); a hidden route asked for by name gets the hidden refusal (no name back); at most 20 000 structures per answer |
| `libraries` | anyone managing rights somewhere, or maintaining a library | no | the store's own listing with the asker's rights (entries they may not see left out) |

**Host mode** (the server inside the app): the database's connection
string, password file and TLS are those of `ohl network serve`; the
string holding a password stays in memory (never shown: the Settings
tab parses it for its host and name), nothing of the host form is saved.
The first network admin is made only while the network has none (the
rights function's own rule). The app signs in to its own server through
the protocol with the admin's personal invitation, on 127.0.0.1.

**Accepted**: the overview's counts and the map's bounds tell a line
admin how much of the network they see (not what the rest is).
Reads are not audited (an app refreshes them every few seconds; the
audit would fill with them).

## The admin messages of stages C to F (2026-11-28)

*In active development, not approved yet.* The messages of OHL-Server's
stages C to F (`crates/ohl-server/src/admin.rs`, `network_admin_cf.rs`;
tests `admin_cf_tests.rs` and the app's `tests/stages_cf.rs`), admin
messages version 2 (`NetworkInfo.admin` = 2; additive, protocol 3 kept:
an app of this version works with a server of version 1 and hides these
pages). They pass the same gate as A and B (joined, not seeing as
another, managing rights somewhere or maintaining a library) and the same
pace — except the pieces of a file (`download`, `upload`), paced on a
bucket of their own (32 a second, 64 at once: 16 MB/s at most per
connection).

| Message | Who may | Audited | What it could leak or do, and why it does not |
|---|---|---|---|
| `shared_towers` | the gate | no | only towers the asker may see, and of each only the routes they may see (the rights' one function per object); 5000 rows at most, the count whole |
| `shared_tower` | the gate; who may edit: network admins and who manages rights on its line | no | a hidden tower gets the hidden refusal (no name back); the editors are users whose rights allow editing it — a line admin learns it of their own line only |
| `twins` | the gate, on a line the asker sees something of | no | the store's twin query; a pair is listed only when the asker sees both towers (tested: a line admin asking of another line is refused) |
| `library_page`, `uses` | the gate | no | the store's own listings with the asker's rights (kinds, files, entries, requests and uses they may not see left out; a request of a line they cannot see loses its line and reason); `maintain` only shows buttons — every change is decided by the store |
| `library` | the store's one function (`Network::library_command`: maintainers of the kind, a grant by one who did not ask, unlocking by network admins) | yes, by the store (successes and refusals) | only the maintainers' commands (lock, grant, refuse, release, withdraw, restore): no file text and no request is made from the admin app; a refusal needs a reason (tested); the server reads the libraries again at once |
| `pins_plan` | the gate, on a line the asker sees something of | no | the store's plan on the server's own session, nothing written; whether the asker may carry it out is the store's `check_pin_rights`; kinds, files, entries and routes they may not see left out, in the words too, by the filter of a [route's plan](#a-routes-library-pins-2026-12-27) |
| `update_pins` | the rights (`check_pin_rights`, a built line's review) | yes (`admin.update_pins`, and the line's own log) | planned again on the authority and carried out as the server's own command (`Op::LibraryPins` is never a client's, as for OHL-Design) |
| `lines` | the gate | no | only lines the asker sees something of; `may_export` is the rights' answer |
| `export_line` | export on the **whole** line (as `ohl network export`) | yes (`admin.export_line`, with its size and revision; a refusal as refused) | written on the exports' thread with a reader connection of its own (one snapshot); into a folder of the server's copies folder named by a random token (never a name the app gave as a path); a user whose rights changed meanwhile gets nothing (the file removed, the refusal audited) |
| `download` | the connection that asked the export | no | the token is random (24 characters) and checked against the connection: another connection is refused (tested); 512 KB a piece; past the end refused |
| `upload_start`, `upload` | network admins | no (the import is) | 8 GB at most; the name kept to letters, digits, `.`, `_`, `-`, space, cut to 120 characters, its folder part dropped, `.ohl` required (tested with `../copy.txt` and `../copy.ohl`); written into a token folder of the server's own; pieces in order only, never past the size announced; two files per connection at most |
| `import_line` | network admins (as `ohl network import`) | yes (`admin.import_line`, and the store's own import row) | the store's import (one transaction: a refused import leaves nothing); the file removed after; the line served at once; then the rights read again — every connection whose rights changed is let go, the importer's too (the app joins again) |
| `transfer_done` | the connection holding it | no | removes its folder; a connection's files go with it when it leaves |
| `audit` | network admins (as `ohl network rights audit`) | no (a read) | parameters bound, never spliced into the SQL; times checked for their form first; 1000 rows a page at most |
| `identities` | network admins | no | issuer, subject and user only (no token is kept anywhere); mapping and unmapping go through `change` (the rights' one function, network admins, audited) |
| `explain` | the gate; about a target the asker may see | yes (`explain`) | the rights' own `explain` (assignment numbers only); a target the asker may not see gets the hidden refusal |
| `set_setting` | network admins (the store checks again) | yes (by the store: before and after) | only settings the store knows, each value checked (`backup_max_age_hours`: 0–8760 h) |

**The map's background** (the app, not the server): no request is made
anywhere until the admin types a URL and ticks it (empty and off by
default; no third-party default); only `http(s)://`; 15 s, 32 MB, no
redirect; the image decoded by the `image` crate (PNG, JPEG). The URL is
kept on the admin's computer only; the map server learns the view's
area. The CSV export of the audit writes on the admin's computer what a
network admin may read anyway; a field starting `=`, `+`, `-` or `@` is
kept as text (no formula runs in a spreadsheet).

**A region drawn** whose edges cross is refused by the rights' check of
a scope (`Scope::check`, `region_self_crosses`) — the server's, not only
the app's.

**Accepted**: the import runs on the authority (it needs the network's
writer): other users wait for it (seconds). A file held for a
connection lives on the server's disk until fetched, imported, cancelled
or the connection ends (a server stopped meanwhile leaves its copies
folder to the IT, as for offline working sets). Who may edit a shared
tower tells a route admin which users have rights on their own line.

## Rights on branches over routes (O17, R4, 2026-12-11)

*In active development, not approved yet.* What R4 adds to the rights'
one function (`ohl_session::rights`) and to a project file's rights
(`ohl_session::branch_rights`), reviewed before any real data reaches a
branch over routes on a network (R5). Tests: `branch_rights_tests.rs`
(two properties over random data and the cases below) and the app's
`tests/routes_page.rs`.

| Threat | What prevents it |
|---|---|
| A grant on a branch used on main or on another branch | A scope naming a branch covers only `Target::OnBranch` of that branch (`Compiled::covers`); on main only grants of no branch are picked. Property: removing every assignment on a branch changes no decision on main nor on a branch none names. In a project file the member's grants are read only while the line worked on is that branch. |
| A delegate holding more than who gave | Each grant on a branch carries its giver's rights compiled with it and counts only where they allow the same (`cap`); a cycle of givers, an unknown giver or more than four givers along the chain give nothing. Property: whatever a member may do on a branch by such a grant, one of its givers may do too. In a project file: given by an admin, no cap; by the maker, the maker's own grants while a designer; by anybody else, nothing — read at each command. |
| A widening extending a contractor's rights to another route | Grants on a branch name their routes (a network's scope a route; a project file's grant its `routes`, filled when given); the branch's routes are never read to decide an object. Property: widening changes no decision on the branch's objects. The grants not given on the new route are listed and extended one by one by who may give there. |
| A designer of the route editing someone else's branch | A project file refuses commands, commits, bringing in, submitting and merging by a user who is not its maker, an admin or a member (`check_branch_work`); on a network, the maker's own grants and the admins' (`manage_rights`) apply, a designer's of no branch do not. |
| Approving one's own work; an approval outliving a change | The maker never approves (`may_approve`, `decide_route_approval`); the merger's own approval does not count; an approval is kept with the branch head's tree of its route and lapses when that part changes. An admin merges alone, as for every review (decided 2026-10-26). |
| A rejected part merged all the same (2026-12-25) | A reject counts for its route's part as it is. Every way into the mains asks the same function (`check_no_reject`): the merge of a branch or of a merge group, a line's merge, a review merged by its number; for everybody, admins included, and also for a route that needs no approval. It ends when the part changes, or with an approval of that route given after it by who may approve it: never by the branch's maker, nor by submitting again, nor by an approval of "every route". The property over random users asks it of every merge. |
| An older program told more than is so (2026-12-25) | The review's one state is `approved` only while every route needing it is approved and none is rejected, and goes back to `open` with each commit on the branch. A rejected route is told as needing an approval, so an older page lists it as waiting. An approval that would end somebody's reject names whom it knows of (`over`); an older program does not, and is refused. |
| A member's change reaching an object of another route through a cascade | The objects a command changes are decided after expansion (deletions with what they take along); their routes read before and after the command (a trial in a unit taken back, then the command again); a section, jumper or spacer on several routes needs a grant on each. Settings and library files only by a grant naming `meta` or `library`. |
| Names of hidden objects leaking through the page or a refusal | On a network the branch's page stays filtered by the one function (R3: counted, never named); a branch is seen by whoever sees something of one of its routes (question 10 of the plan), its objects as their rights let. A project file has no hidden objects. |
| Rights on branches set on a network before its server can keep them | The network store refuses an assignment naming a branch (no column until R5's schema step); the four new operations and the nine of R2 are refused by a network's server (`Need::Refused`). |

**Accepted**: in a project file the rights are as strong as the file —
whoever holds the file can edit its notes (as every right of a project
file since ADR-0005; a server holding the file enforces them). An older
build ignores the notes: every designer works on every branch there, as
before R4. A member's command runs twice (once to read its objects'
routes after it, taken back); see the decision log for its time.

## Branches over routes on the server (O17, R5, 2026-12-11)

*In active development, not approved yet.* A network's server serves
the operations on branches over routes (R2's nine, R4's submission and
approvals), decided by the network's one function before each act and on
every object after it, in the same unit of work (refused: nothing stays).
Tests: `crates/ohl-server/src/route_branch_tests.rs` (a scenario and a
property over random commands, branches, grants, approvals and merges by
random users through the server: no object of main or of a branch changes
outside the rights of who asked) and `schema_10_brought_to_11`
(`ohl-store-pg`).

| Threat | Rule | Where |
|---|---|---|
| A designer of the route works on someone else's branch | edit on the branch (`Target::Branch`): its maker, its members, its routes' admins | `network_rights::check_route_branch` |
| A member writes on main or on another branch | the objects of a command on a branch decided with `Target::OnBranch` (that branch only) | `network_rights::check_objects` (`on`) |
| A grant on a branch given by anybody | its maker or who manages rights on the route named; on a route it covers and has not merged | `ohl_store_pg::rights` (`may_give_on_branch`) |
| A merge bypasses a protected route | each built or protected route's part approved by somebody else than the maker and the one merging, who may still approve it now; else the route admin merges | `network_rights::approved_routes`, `check_guarded_routes` |
| A merge's changes outside the merger's rights | its objects decided on main as edits of the merger | `network.rs` `apply` |
| The generic merge used for a branch over routes | *Merge* or *Bring in* of a branch over routes into main refused (only its own merge) | `network_rights::need_on` |
| The maker approves their own work | refused (four eyes) | `may_approve` |
| A hidden branch or object named | a branch the user does not see: the fixed refusal; the overlay counts hidden objects, never names them | `check_route_branch`, `branch_overlay` |
| An act on a branch not traced | every accepted act in the network's audit (`route_branch`), every refusal as before | `network.rs` |

**Accepted**: a branch's record (its maker and routes) is the session's,
kept in the model's settings as in a project file; the network's tables
`route_branch` and `route_branch_route` are written from it in the same
unit, so they never disagree. A route a branch only reaches has no grant
on it until the branch is widened (question 39). A checker reviews on a
branch only with a grant there (question 38).

## Exported files coming back as branches (O17, C4, 2026-12-12)

*In active development, not approved yet.* A new path accepts a file:
an exported project file sent whole (`import_branches`, base64 inside
the protocol's message — the message size limit and the large-message
budget apply) or named on the command line by an admin hosting the
network (`ohl network import-branches`). The file is written under the
server's own folder with a random name, opened read-only, and removed
after. Tests: `crates/ohl-server/src/back_tests.rs` (a scenario through
the command line's path and the protocol; a property over random edits
and rights taken away between the export and the return: a line comes
back only if every object it changes may be changed by its user on the
branch, else nothing of it is kept) and `schema_11_brought_to_12`
(`ohl-store-pg`).

| Threat | Rule | Where |
|---|---|---|
| A file made elsewhere imported as the network's work | refused whole unless its `network.offline` names an export recorded on this network, for this model and base | `network_back.rs` `import_branches` |
| Another user's export brought back | refused whole: only its exporter brings it back | `import_branches` |
| A forged file's objects beyond its export | its changes found against the export's recorded tree (`offline_changes`), never read from the file's own claims; read-only objects changed ignored and listed | `ohl_session::offline`, `network_back.rs` `sort` |
| Work beyond the user's rights now | the branch made and its changes applied as the importing user through the server's one function (R4's rights on the branch); refused: the branch and its record deleted, nothing kept | `network.rs` `apply`, `line_back` |
| Library files forced in | library changes left out of the branch and listed (an addition goes through a library request) | `sort` |
| An id of the model overwritten by an added object | renamed `BRANCH-id` (what refers to it following) before it is applied; ids of other kinds refuse the line | `renamed_changes` |
| The same work brought back twice | the export's record keeps each head brought back; a second time refused, naming its branch | `ohl_store_pg::offline` `note_brought_back` |
| What an exported file tells of another line's structure types | a hash only (`type_versions`), and only where the exporter may read each file it is made of: the type's, the routes' own entries and the files a check reads beside them; else left out, and the check on the file says it does not know | `network_offline.rs` `twins_types` |
| A plugin's data the network does not allow | the plugin gate as for a bundle | `plugin_gate::bundle_refusal` |
| An import not traced | every import in the audit (`import branches`), every refused line as `refused` | `import_branches` |

**Accepted**: the list of renamed objects names the model's id the
added object clashed with; that id may belong to a part its user may
not see (only that an object exists under it is said, nothing of it) —
question 36. A rename is made on a scratch copy of the file in the
server's folder (removed after).

## The Routes and Branches pages (2026-12-24)

*In active development, not approved yet.* Admin messages version 5
(`crates/ohl-server/src/admin.rs`, `network_admin_routes.rs`; additive,
protocol 4 kept: an app hides the two pages on an older server). They
pass the gate of the other admin messages (joined, not seeing as another,
managing rights somewhere or maintaining a library) and their pace.
Tests: `admin_routes_tests.rs` (each message asked by a network admin,
the route's admin, another route's admin, a library maintainer, a
designer and a viewer) and the app's `tests/routes_branches.rs`.

| Message | Who may | Audited | What it could leak or do, and why it does not |
|---|---|---|---|
| `routes` | the gate | no | only routes the asker may see; the route's admins only where the asker manages rights; branches only those the asker may see |
| `route_history` | the gate, on a route the asker sees | a hidden route | 500 revisions a page |
| `export_routes` | *export* and *edit* on each route (as `ohl network export-routes`) | yes (the export's own record; a refusal) | the same function as the command line's; two files per connection; the file is held under a random token for that connection only; rights that changed meanwhile: nothing is handed over; 256 routes at most, checked before anything is written to the audit, whose rows are cut at 300 characters; no path of the server in the answer |
| `branches` | the gate | no | only branches the asker may see; hidden routes counted, never named; 1000 rows, the count whole; what each changes is read once and kept until it changes, 50 ms at a time on the thread that serves everybody, other users' requests between (`uncounted`: not all read yet) |
| `branch_page`, `branch_overlay` | the gate, on a branch the asker sees | a hidden branch | hidden objects counted, never named; hidden routes and branches left out; 20 000 objects listed at most, the counts whole; asked while branches are not read yet, the question waits for that (8 per connection), the server does not; the rights are asked again when it is answered |
| `branch_members` | the gate, on a branch the asker sees | a hidden branch | a grant is told to its giver, its subject and who may give or manage there, else counted; who may approve is told only to who may give or manage there |
| `audit` with `branch` | network admins | no (a read) | model and name bound as parameters |
| `preview`, `change` of a route's settings or of a right on a branch | the store's rules, said before saving | yes (`change`; a `preview` naming what is hidden) | see below |

**Hidden and not there are one answer.** Each message about a route or a
branch answers the same words for one that does not exist and one the
asker may not see (tested, both). `change` and `preview` do so too, before the store is
asked.

**A free text may name anything** — a commit's message, a tag's note, why
results are out of date, an act's details. These messages do not search it
for hidden names: it is told to who sees the whole model and to who wrote
it, to others *(told to who sees the whole model)*. An answer that fails
says so to them without the reason, which the server's log keeps.

**Seeing as another user**: none of these messages is answered (tested,
each).

**Rules that hold here**

- *An assignment's number*: taking away one that belongs to a scope the
  asker does not manage says the same as one that does not exist.
- *Reissuing an invitation* shows first what changes, with whether the
  user is connected now and would be let go.
- *A library's scope shows no branch*: a branch is seen by who sees
  something of a route it covers (`a_library_scope_sees_no_branch`).
- *Routes in the branches' list*: of those covered and those waiting only
  the ones the asker may see are named, the others counted
  (OHL-Design's list too, the same function).
- *A refused preview* tells only that the change will be refused.

**Accepted.** A user who sees any object of a route sees the name, maker
and description of each branch over it (the rule of R4).

## A route's library pins (2026-12-27)

*In active development, not approved yet.* Admin messages version 8
(`crates/ohl-server/src/network_admin_pins.rs`; the gate of the other
admin messages passed first: joined, not seeing as another, managing
something). Test: `admin_pins_tests.rs`.

| Message | Who may | Audited | What it could leak or do, and why it does not |
|---|---|---|---|
| `route_pins_plan` | who sees the route | a hidden route | only the library kinds the asker may see; entries, elements and other routes they may not see left out; a refusal that would name a hidden entry says so without it; 200 releases, 500 elements, 300-character audit rows at most |
| `update_route_pins` | who may create, edit or delete the line's library entries it changes (a pin that changes none: edit of that kind's library); on a built route, who may review it whole | yes (`admin.update_route_pins`, and the log entry of the line), and each refusal | planned again and decided again at the act; whole or not at all; only wires, structure types and insulator assemblies |
| `library_page` (`routes`) | as the page | no | the routes the asker may see, their pins of the kinds they may see |

Admin messages 9 (2026-12-31) add one flag per library kind to `route_pins_plan`
and `library_page`: entries of the route's own release are missing on the line.
A notice in `out_of_date` tells the same to who works on the route. Test:
`entries_lost_are_listed_and_put_back`.

- **Pins follow their route** (2026-12-31, `network_follow.rs`): a rename on
  main moves the route's pins and library entries in the edit's own unit of
  work, audited (`library_pins.followed`). Who may rename the route needs no
  right on the library: no entry changes but for the route it names. A new
  route under the id of a deleted one takes neither; its maker is told of the
  kinds of library they may see. Saved and open working sets follow only where
  their owner may see the new id. Test:
  `a_routes_pins_and_the_working_sets_follow_it`.
- **Accepted.** Who makes a route under the id of a deleted one learns that it
  had library releases of its own, and which.
- **Who is told** sees the route and the library kind: the page, the window and
  the notice are filtered by the same two questions as the pins themselves. No
  entry is named.
- **What a merge, a revert or a roll-back says of the releases** (2027-01-01, `Told::for_who`) names routes, library files, entries, versions and
  releases: each is told only if the asker may see the route, the library kind and the entry. The others are counted (*2 more, not shown to
  you*), and a route of theirs that is *NOT CHECKED* stays said. A merge's plan gives these notes only to who sees the whole line, and the lists
  kept with the revisions leave the server only in a copy or an export of the whole line. Test: `the_releases_are_told_to_who_may_see_them`, with a designer of one route and one denied the
  wires.
- **Putting them back** is `update_route_pins` with the pins the route has:
  the same rule, audited, planned again at the act. It brings the entries of
  the line's other routes back too, each decided by the right to make that
  entry; that others came back is said, not which.
- **Accepted.** Who sees a library kind but not one entry of it is told that
  something of the release is missing, not what.

- **Rights naming something gone** (2026-12-31, `network_admin_lapsed.rs`):
  part of the answer to `rights`, for the assignments and route settings the
  asker manages, nothing changed and nothing audited. Who may not see all of
  the line gets one text for what is not there and for what is hidden from
  them. Test: `rights_naming_something_gone_are_listed`.

- **One filter for every plan** (`NetHost::known`): a route's, a whole
  line's (`pins_plan`), and the answers to OHL-Design's request to update
  library pins (*nothing to update*, *refused*). Kinds, files and entries
  of the library, routes and elements the asker may not see are left out; a
  reason naming one of them is said without it and kept whole in the audit.
  Whether something moves and who may move it is decided on the plan itself.
  In that request a route the asker may not see is one that is not there.
  Test: `a_lines_plan_names_nothing_hidden`, with a deny on a kind and on
  one entry.
- **A route's admin** sees the plan of their route and does not move its
  pins without the right on the line's library: as before, one rule for
  the command line, OHL-Design's request and this page.
- **Hidden and not there are one answer**, for the line, the route and the
  library kind (tested).
- **A route's library entry is decided as the entry of its library file**
  (kind, file and entry), when it is made, changed, taken away and seen: a
  right or a deny on `cables` holds for the routes' wires too. Taking a
  route back to the line's library takes entries away, and is decided so
  (tested with a deny on the line's wires).
- **Other routes' results**: the routes marked out of date reach every
  route of a tower a changed element stands on; who may not see one of them
  is not told of it.

**Accepted.** A built route whose tower stands also on a route whose pins
move gets results out of date by it: the elements stay as they are, and
the worse version counts.

## Branches submitted, approved and merged in OHL-Design (2026-12-24)

*In active development, not approved yet.* The message `on_branch`
(`crates/ohl-server/src/on_branch.rs`, `network_branches.rs`), for every
user of a network. Tests: `on_branch_tests.rs`, the property over random
acts in `route_branch_tests.rs`, and OHL-Design's
`tests/network_branches.rs`.

| Question or act | Who may | Audited | What it could leak or do, and why it does not |
|---|---|---|---|
| `page` | who sees the branch | a hidden branch | the page OHL-Server has, the same function: hidden objects counted |
| `standing` | who sees the branch | a hidden branch | members and approvers as in `branch_members`; reviewers told to who works on the branch or decides on it, else counted; merge groups only of routes the asker sees |
| `plan` | who may merge | a hidden branch | conflicts and changes of objects the asker sees, a conflict's words naming its own object only; the others, and those of renumbered objects (an id may be another object's now), counted, and the merge then refused; the changes without their values; 300 conflicts, 4 MiB and 300 changes at most; one at a time per user in the queue of heavy questions |
| `submit` | who works on the branch | yes, and each refusal | the branch open, everything committed |
| `submit` with `route` (2026-12-25) | who works on the branch and sees the route | yes, and each refusal | that part asked for again in the open review; it ends no reject, names no reviewer |
| `decide` | review on the route on that branch, never the maker | yes, and each refusal | see below |
| `reject` (2026-12-25) | review on **every** route the branch changed, never the maker | yes, and each refusal | the review closed, every route rejected; routes the asker does not see are counted in the refusal |
| `merge` | who works on the branch, with edit on main of what changes | yes, and each refusal | decided a second time object by object, as every merge is |

**A branch over a working set** (2026-12-27; `network_set_branches.rs`) is
asked for and merged by the same messages, and listed by `route_branches`
(`team`: whom it is shared with). Tests: `set_branch_tests.rs`, OHL-Design's
`tests/network_branches.rs`.

| Question or act | Who may | Audited | What it could leak or do, and why it does not |
|---|---|---|---|
| the list, `standing` | its maker, its team, who sees the whole model | a hidden branch | to everybody else, a route's admin too, it is a branch that is not there; routes the asker may not see left out |
| `plan` | its maker, its team | a hidden branch | as a branch over routes' plan, by the same functions; what the branch adds is told by the place it has on the branch, and only by rights on main (this branch gives none) |
| `merge` | its maker, its team, with the right on main to what changes | yes, and each refusal | for the state of the branch and of main looked at; on a built or protected route the route's admin only; a protected main, a pending library draft: refused; decided a second time object by object |
| `page`, `submit`, `decide`, `reject` | nobody | each refusal of an act | answered in words |

- **Decided at the act**: each act reads the rights as they are when it is
  carried out, not as when the page was drawn. A right taken away in between:
  refused (tested).
- **Bound to what was seen**: each act names the state its user looked at.
  A commit since, or for a merge a change of the mains: refused, never carried
  over (tested). A decision naming no state is refused.
- **Four eyes**: the maker of a branch does not approve it (tested). An
  approval counts at the merge only while its giver may still approve
  (tested).
- **A reject holds its route** against every merge, whoever makes it, and is
  ended by a change of the part or by who may approve it, who names whose
  reject they know of (tested; also with the messages of an older program). A
  rejected route the asker does not see is told as *a route you may not see*,
  without who rejected it (tested); the branch's acts say who rejected
  something, never on what. `a_reject_is_one_routes_and_the_others_are_merged`.
- **Hidden and not there are one answer**, for the branch, the model and
  the route (tested, each question and act).
- **Who may review a route approves its part of every branch covering it**
  (question 38, closed 2026-12-25; it widened who may approve). One function
  decides (`ohl_session::rights::may_approve`), for the act, the page and the
  merge alike:
  - the right must hold the **route whole**, on main: a checker of some
    structures or one kind of object does not count;
  - it gives **that route's part** and nothing else on the branch: no
    editing, no submitting, no merging, no other route, not the model's own
    history, not a route the branch only reaches;
  - **never the maker**; a deny on the route or on everything wins;
  - what they may not see is counted, never named. An object the branch
    **added** is shown by the routes it lies on there, since main has no
    place for it (else a route would be approved with something added to it
    unseen); to who is denied a region or a part of a route it stays
    counted, since whether it lies there is not known;
  - an approval counts at the merge only while the right still stands, for
    the route's part as it was approved;
  - the audit names the assignment it came from; the server writes it, no
    message can (`Op::DecideRouteApproval`'s `right` is never read from one);
  - the Assignments page, *What changes* and a user's own rights in
    OHL-Design say it, for assignments made before too.

  Tests: `a_route_reviewer_approves_the_routes_part_of_every_branch` and the
  property over random rights in `branch_rights_tests.rs`;
  `a_checker_of_a_route_approves_its_part_of_every_branch` in
  `on_branch_tests.rs`.
- **Seeing as another user**: nothing is answered, nothing done (tested, each).
- **Sizes**: names 200 characters, texts 2000, 50 reviewers, 1000 routes;
  the client's own pace holds here too.
- **What failed** is told whole to who sees the whole model, to others
  without the reason, which the server's log keeps.

**Accepted.** `seen` tells who may merge that some route's main moved, a
hidden one too, not which. Four eyes are asked of the branch's **maker**
and, at the merge, of who merges: a member who worked on a branch somebody
else made, and may review the route, may approve it (the rule of R4).

## The review of the code (2026-12-24)

*In active development, not approved yet.* What the server checks since
this review, with the test that fails when the check is taken out
(`review_tests.rs` unless another file is named).

| What | What is checked | Test |
|---|---|---|
| Settings | decided as an edit of main, whichever branch the request names (a project file's server and a network's; a network: with every route protected against direct changes) | `locks_settings_and_words_follow_the_rights`, `a_setting_on_a_branch_is_decided_as_mains` (`security_tests.rs`) |
| Soft locks | on an object the asker may edit, on the line they follow; kept by line, told to who follows it and sees all of it | `locks_settings_and_words_follow_the_rights`, `a_line_not_seen_is_a_line_not_there` |
| Order of the answers | rights first, then locks: a refusal says neither that a hidden object is locked nor by whom | `locks_settings_and_words_follow_the_rights` |
| Lines | a line the asker sees nothing of is answered as one that is not there, in every request that names one; its plugin set is not told | `a_line_not_seen_is_a_line_not_there` |
| Words of a change | told to who sees all of it, else *a change that reaches further than what you see* | `locks_settings_and_words_follow_the_rights` |
| Ids in a refusal | looked for as words, as `kind/id`, and whole where an id is more than a word | `a_refusal_does_not_name_what_is_hidden` (`network_rights.rs`) |
| Names of branches over routes | kept (the record, rights and approvals go by the name) | `a_branch_over_routes_is_not_renamed` (`ohl-session`) |
| Library changes that follow a structure | allowed with the structure's change; the file on its own asks for the library's right | `a_structures_files_go_with_it_and_copies_have_a_folder` |
| Library changes undone or brought in | every check and package after them reads the libraries again | `an_undone_library_change_is_undone_in_the_checks` |
| What a check says of a file | the file and the reason, no line of its text and no folder of the server | `packager.rs`, two tests |
| Joining | an address shows first that it is reached; 128 connections at once may be on their way, each for 10 s; one of the server's places is taken after the join | `unfinished_connections_do_not_keep_a_user_out` (`hardening_tests.rs`) |
| Large messages | 30 s plus 1 s per 256 KiB to arrive, then their share of the budget is free | `a_large_message_has_a_time_to_arrive` (`hardening_tests.rs`) |
| The identity provider's keys | fetched by one sign-in at a time, at most every 30 s; the others use the keys held | `a_silent_provider_does_not_hold_the_others` (`oidc.rs`) |
| The server's certificate | kept beside the invitations' key when there is a key file, readable by the server's user only, never replaced: an invitation handed out goes on naming the server it was made for. Whoever reads that file can pass for the server: it is kept as the key is | `personal_invitations_do_not_follow_from_the_code` (`security_tests.rs`) |
| The admin app's host form | a connection string that holds a password is not kept with the app's settings; the folder it keeps a network's key in is its user's only | `a_string_with_a_password_in_it_is_told_from_one_without` (`ohl-store-pg`), `first_use.rs` (`ohl-server-app`) |
| The folder of copies | only the server's user may enter it; made again when it is gone, refused when others may enter | `a_structures_files_go_with_it_and_copies_have_a_folder` |

**Accepted.** Ids with a hyphen are looked for whole in a refusal; a
part of one is not. A sign-in token that cannot be checked because the
provider does not answer counts as a wrong code for the address's wait.

## A route marked up to date (2026-12-27, protocol 5)

*In active development, not approved yet.* One operation, `MarkUpToDate`, and
one message of a network's server, `OutOfDate`.

| What | What is checked | Test (`mark_tests.rs`) |
|---|---|---|
| Who may | who may edit the whole route on main (a built or protected one: its route admin); a viewer, a designer of a part or of another route and a library maintainer may not. On a shared project a designer no edit right limits, main protected: an admin | `a_route_is_marked_up_to_date_for_everybody_on_a_network`, `…_on_a_shared_project` |
| A hidden route | answered in the same words as one that is not there, before anything is said of its mark, whichever branch the request names | the first |
| Seeing as another user | changes nothing, as every operation | the rule of all operations (`rights_tests.rs`) |
| The mark taken off | only as it was seen; changed since, or gone, it is refused | both |
| The audit | who, which route, how many changes since which log entry: numbers, no text of the changes; in the same step as the mark | the first |
| What a copy is told (since 2026-12-31 also that a route's own library entries are missing, by library kinds the user may see: [admin messages 9](#a-routes-library-pins-2026-12-27)) | the routes of its own working set its user may see, the last change of each, 500 characters at most, a text naming something hidden replaced; only when it changed since it was told | the first |

**Accepted.** Who may see a route that is out of date is told that something
beyond what they see changed, and by whom, without its name.

## A working set's rows after a change (2026-12-28)

No new message. After a change a working set is worked out again only as far as the change reaches
([how and how fast](performance.md#a-working-set-fed-only-as-far-as-a-change-reaches-2026-12-28)); what a member may see is decided as before:

- **Every row passes the rights' one function** (`visible_to`, network_rights.rs), whether its set was kept or worked out again; many objects are asked about side by side.
- **The places the rights are decided on follow each change**: also of the structures beside an alignment that moved, their sections, jumpers and spacers, and of the route itself.
- **Rights that depend on the place** (a part of a route, a region): the users of all the set's structures are worked out again at every change that touches the set.
- **A change of rights** lets the member go, who joins again under the new ones: no kept set lives on under other rights.
- **What a change hides from a member leaves their open set with it** (2026-12-29), and what it shows comes whole, before the change's own message. Asked
  about again: what the change named, what lies elsewhere since, what came to or left a part of a route the member has rights on, and all that is drawn by
  these. What the member was sent says what is to be taken back. A perimeter of which something is hidden goes whole.
- **Who sees an object sees all that it refers to** (a section's structures, the routes a structure names, …, all the way down): nothing in a copy
  names what the copy may not hold.
- **An edit of an object taken away** is refused like that of any object out of sight, naming nothing; the member's own program, which held it, names it.
- **A route's own library entry names only routes seen** (2027-01-01, `rows_seen`): the routes that hold it are in its row, and who does not see the
  whole line gets those they may see; an entry of none of them is not in the copy. The same for an offline working set, and so for the
  [list of releases](data-model.md#the-library-releases-routes-held-at-a-revision) in its file. Test: `the_releases_are_told_to_who_may_see_them`.
- **The notice says how many** objects went, never which nor where to.
- **Checked against the whole**: debug builds and tests work out every set of the model again after every change, whole and by looking at every object, and
  compare what it holds, the users told, the rows sent and the places kept; a difference refuses the change. Every object of the set is asked about for it,
  whatever the change named.

- **A merge is decided as before** (2026-12-30): who may merge, each object it changes, and who may see the change (only who sees the whole line). A review's
  merge is decided on its target, whichever branch it is asked from. What is renewed after it comes from the change as logged.
- **The routes kept in the database** (by which it is decided who sees a use of a library entry) follow each change, also of what the change does not name,
  and are compared with the lines when a server starts.

Tests: `sets_are_fed_as_if_worked_out_whole_whatever_the_rights` (a viewer of all, designers of a route, of two and of a part, a viewer of a region, denies on
an object and on a part of a route; every kind of edit, undone and done again, a merge, rights changed in between; after each, every copy is what its member may
see of the set, and twins with the same rights who join anew get the same), `an_edit_of_an_object_taken_away_is_refused_the_others_stand`,
`a_set_kept_is_the_set_worked_out_whole`; in OHL-Design `an_edit_of_what_others_took_is_refused_by_name`; of merges `a_merge_is_followed_as_the_model_made_again`, `a_merge_stopped_between_its_parts_leaves_nothing`,
`no_result_stays_up_to_date_whose_inputs_a_merge_changed`.

## Rights and ids

An assignment and a route's settings name objects by id. On the main branch
they follow what they name, in the edit's own unit of work and before
anything of the edit is told (`ohl_session::rights_renamed`,
`Network::rights_follow`):

- **Told by a rename**, or by the undo or redo of one (from the log):
  every right goes along. A command of several is followed step by step
  (a rename, a deletion, one made on a free id): what stands under each id
  in the end, and what it was before; the undo is that turned round. Where
  it brings another object back under the id left, a deny is on both.
- **An id that is another object's now** — one was renamed onto it, made
  anew under it, or stands there after a merge — ends the roles left on it,
  also those of an object deleted long ago. Denies stay.
- **Not told** (a merge, a roll-back, an object deleted and one made under
  another id): a role given never moves. A deny,
  *built* and *protected* stay and come on every new object that may be the
  one they named; an owner group does not. Only an object whose id was free
  before counts, or one whose id has changed hands; a route only by the
  alignments that led along the old one, or by its data where it has a new
  id: a route that was there before never.
- **In doubt**: a denied part of a route that cannot be worked out is the
  whole route; an object the main branch has no place for is not told to who
  is denied an object or a place (but to the maker of its branch).
- **Written** with the edit or not at all, each in the audit
  (`rights.followed`).

Tests: `a_deny_stays_on_its_pylon`, `a_part_and_a_protection_stay`,
`nobody_moves_rights_by_moving_pylons`,
`numbers_moved_down_take_their_rights_along`,
`a_deleted_route_gives_its_rights_to_none`,
`what_restricts_comes_on_all_it_may_be`, `ids_are_followed_step_by_step`,
`what_an_object_may_be_under_another_id`.

## Not reviewed here

The desktop applications, the plugins' sandbox (ADR-0003, its own
review), the web client's page itself (it shows what the server sends),
and PostgreSQL's own configuration (the operator's IT: `pg_hba.conf`, TLS on
the database's side, disk encryption).
