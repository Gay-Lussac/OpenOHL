# Connecting to a project or a network

*Built 2026-12-26, in active development (not approved yet)*
([decision](../development/decisions.md#2026-12-26-one-button-that-connects)).

To work with others you need an **invitation**: a line that begins with
`ohl://`. It leads to one of two things:

- **a project someone shares** from their computer
  ([Server mode](server.md)): it opens whole;
- **a network** on a server ([A network's server](server.md#a-networks-server-in-active-development)):
  you pick what to work on.

The invitations of both look the same, and you need not know which one you
have: **Connect to…** finds it out.

## The Connect to… window

![The Connect to… window: the sentence on what it does, the Invitation field with an example invitation ohl://192.0.2.20:4433/…, "Invitation without an end date." in green, the User name tester, What it leads to with "A project someone shares: it opens whole" and the line on the copy and on newcomers, the buttons Connect and Cancel](../images/user-guide/connect-to-a-project.png)

**What it does**: asks the server of your invitation what it is, then
connects you to it.

**How to use it**:

1. **Connect to…** on the start page, or File › **Connect to…**.
2. Paste your **invitation** and check your **user name** (your computer's
   login name is filled in).
3. Read under **What it leads to** what it is, and press **Connect** (or
   Enter):
   - **A project someone shares: it opens whole.** *receiving the project: x
     of y MB*, then it opens like any project ([Joining](server.md#joining)).
   - **A network: you pick what to work on.** The [Pick a working set](working-set.md#the-pick-a-working-set-window)
     window opens; your saved working sets are in it. When the network
     takes your organisation's sign-in, you can use that instead of the
     invitation's code ([Signing in to a network](sign-in.md)).

![The Connect to… window for a network: "Personal invitation, valid until …" in green, the user name tester, "A network: you pick what to work on", the heading Sign in with your organisation with "This network also takes your organisation's sign-in (…)" and its button, the buttons Connect and Cancel](../images/user-guide/connect-to-a-network.png)

**The window**, top to bottom:

| Control or line | What it does |
|---|---|
| The sentence, **(?) more**, **User guide ↗** | What the window is for; **(?)** says what the server is told before you connect; **User guide ↗** opens this section. |
| **Invitation** | `ohl://HOST:PORT/CODE/FINGERPRINT`, from the person who shares the project or the network's administrator: the server's address, your access code, the server's certificate ([Invitations](server.md#invitations)). Under it: *Personal invitation, valid until …* or *Invitation without an end date* (green); *This invitation expired on …* or what is wrong with the text (red). |
| **User name** | The name your invitation, or your organisation's account, is for. With the general invitation of a project: a name the project does not know yet — you get the role its host chose for newcomers ([Host this project](server.md#the-host-this-project-window)). |
| **What it leads to** | *asking the server what it is…*, then its answer in words, with what comes next. |
| **Ask again** | Only when the server could not be asked: asks once more. |
| **Sign in with your organisation** | Only for a network ([Signing in to a network](sign-in.md)). |
| **Connect** / **Connect with your sign-in** | Connects (Enter). Greyed until the server said what it is; its hover says what is missing. |
| **Cancel** (Escape, the window's ✕) | Closes the window; nothing is joined. Also while it connects or receives: that ends, and nothing opens later. |

**When the server does not say what it is.** A server of an older version
does not. The window never guesses: it says so and lets you choose, in the
same words. The person who invited you knows. A wrong choice opens nothing
and is said at once; choose the other one. One thing to know: a
project's general invitation lets a new name in once. If you chose "a
network" by mistake, the project knows your user name from then on: give
another one, or ask its host for a personal invitation.

![The Connect to… window with an older server: "This server does not say what it is: its version is not this program's. The person who invited you knows. Choose:" and the two choices, a project someone shares or a network; Connect greyed](../images/user-guide/connect-to-an-older-server.png)

**When it does not work**, the window says why, nothing is joined, and what
you typed stays:

| What it says | What to do |
|---|---|
| *Another server answers at this address …* | The certificate is not the one your invitation names: ask for a new invitation. |
| *The server does not answer …* | It may be stopped, or not reached from where you are (UDP, the port in the invitation). **Ask again** once it runs. |
| *The server and this program do not understand each other* | One of the two is older: the line below it says which protocol each speaks. Update the older one. |
| *This invitation expired …*, *This invitation was reissued …* | Ask for a new one, or use your newest. |
| *The invitation's code is not valid for this user name* | Check both. After a wrong code the address waits 1 s, 2 s, 4 s … before the next try. |
| *NAME is a user of this project: join with your personal invitation (ask the host)* | You used the general invitation, which is for new names only: ask the host for a personal one, or give another user name. |
| *NAME is not a user of this project* | Its host lets no newcomers in. |

**Good to know**:

- **Who is asked**: only the server in the invitation you gave, once the
  invitation is complete. It learns nothing of you: neither your user name
  nor your code is sent before you press **Connect**. It answers whether it
  shares a project or serves a network, and which organisation's sign-in a
  network takes — never a name of a project or a line. Nothing is asked when
  OHL-Design starts.
- An answer counts for its own server: change the invitation's address or
  certificate and the new one is asked.
- **Closed while it receives a project**: the server sees you leave, what
  was received goes, and the copy of your last join stays as it was. With a
  project's general invitation your user name is known there from the moment
  you pressed **Connect**: next time give another one, or ask for a personal
  invitation.
- **While you host a project**, the [Stop hosting](server.md#the-stop-hosting-window)
  window asks first; hosting stops once you are connected.
- Nothing is computed here: no theory page.
