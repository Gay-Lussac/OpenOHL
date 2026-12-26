# Signing in to a network

*Built 2026-11-20, in active development, not approved yet*
([decisions](../development/decisions.md#2026-11-20-country-server-the-rest-of-the-exports-thread-and-the-sign-in-window),
[a network's server](server.md#a-networks-server-in-active-development)).

You connect to a network with the **invitation** its administrator gave
you, or — when the network's server offers it — by **signing in with your
organisation's account** in your browser. Both are done in the
[Connect to… window](connect.md#the-connect-to-window) (File › **Connect
to…**, also on the start page); then you pick your working set
([Working sets on a network](working-set.md)).

## Sign in with your organisation

The part of the Connect to… window that shows once the server said that it
is a network's:

1. *This network also takes your organisation's sign-in (provider)*: press
   **Sign in with your organisation ↗**. *This network takes invitations
   only*: connect with the invitation.
2. Your browser opens your organisation's sign-in page; sign in there as
   you always do. The window says *Finish signing in in your browser*;
   **Cancel** stops it.
3. The browser says *Back to OHL-Design: you may close this tab*, the
   window **Signed in as …**.
4. Check your **user name**: the one your organisation's account is for.
   Press **Connect with your sign-in**.

The invitation is still needed, for the server's address and certificate;
its code is not used. A sign-in is forgotten when you give the invitation
of another server.

**Good to know**:

- **OHL-Design never sees your password.** Your organisation's sign-in
  happens in your own browser; it answers OHL-Design on this computer
  only (a port opened for that sign-in, closed after it), with a one-time
  code that only this sign-in can use (PKCE). What it gives back — an ID
  token, and a token to renew it when the provider gives one — is **kept
  in memory only**: never written to disk, never logged, gone when
  OHL-Design closes. Joining again after the connection was lost uses
  it, renewed when it is older than 50 minutes; when it cannot be
  renewed, sign in again.
- **An expired invitation**: personal invitations end after a number of
  days — **90 by default** since 2026-11-20 (`ohl network serve
  --invite-days N`; `0`: until reissued). Ask a network admin for a new
  one, or sign in with your organisation when the network offers it.
- **A reissued invitation**: when a network admin gives you a new
  invitation, every older one stops working (and a user connected with
  one is let go). The window says so — *This invitation was reissued … use
  your newest invitation* — with the server's own words below it.
- **Your organisation's account not on the network yet**: the server
  refuses it until a network admin maps it to your user
  (`ohl network rights map-identity`); the window says so.
- A server of before 2026-11-20 does not say that it offers a sign-in:
  connect with the invitation.
- The web viewer offers the organisation's sign-in too (2026-11-21,
  below).

## In the web viewer

*Built 2026-11-21, in active development, not approved yet*
([decisions](../development/decisions.md#2026-11-21-country-server-the-web-viewers-sign-in-the-offline-working-set-window-schema-8),
[what the provider must allow](server-deployment.md#sign-in-with-the-organisations-accounts-oidc)).

When the network's server takes the organisation's sign-in, the web
viewer's join page shows **Sign in with your organisation** under the
access code: *This network also takes your organisation's sign-in
(provider)*.

1. Open the viewer's address (`https://HOST:PORT/`) and type your **user
   name**.
2. Press **Sign in with your organisation ↗**: the tab goes to your
   organisation's sign-in page; sign in there as you always do.
3. The provider sends the tab back to the viewer, which finishes the
   sign-in (*Signed in as …*) and joins at once when the user name is
   given; else type it and press **Join with your sign-in**.

**Good to know**:

- **No password passes through the page**, and the tokens are **kept in
  the page's memory only**: never in the browser's storage, gone when the
  tab closes or reloads (sign in again then). Only the one-time values of
  the sign-in under way (a verifier, a `state`, a `nonce` — no token) are
  kept in the tab's session storage while you are on the provider's page,
  and removed as soon as the page is back; the code the provider sends
  back leaves the address bar at once.
- Joining again after the connection was lost uses the sign-in, renewed
  when it is older than 50 minutes; when it cannot be renewed, sign in
  again.
- *The sign-in could not be read / reached from this page*: the provider
  does not allow the viewer's address yet (its CORS and redirect
  settings): ask the network's administrator
  ([deployment](server-deployment.md#sign-in-with-the-organisations-accounts-oidc)).
- The web viewer only views: signed in or not, it does not edit.

