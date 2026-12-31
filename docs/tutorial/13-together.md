# 13. Working together

<img src="../images/tutorial/tutorial-people-two.png" alt="You will end with this: two people on one project, and the structure one of them raised" width="400">

**Goal:** let a second person work on your project at the same time, and see
each other's changes.

One computer **hosts** the project, the others **join** it. You try both
sides here, alone, on one computer: OHL-Design runs twice, and each window
plays one person. You need the line of chapters 1 to 5, and nothing else: no
database, no server to install, no internet.

## Host your project

1. Choose **File › Host this project…**.
2. In the row **Users the project does not know** choose **join as
   designers**: who comes in may change the line. (A *viewer* may only look.)

   ![The Host this project window: newcomers join as
   designers](../images/tutorial/tutorial-host-project.png)

   After chapter 11 a grey line at the bottom says that who joins sees the ground
   *LiDAR ground*, and you *starter-survey*: you gave the first one to the
   checks. There is nothing to do.
3. Click **Start hosting**. The project closes and opens again: from now on
   it goes through the server, which runs inside this window. If the system
   asks whether OHL-Design may accept connections, allow it.
4. Choose **View › People**. The menu stays open, so that you can tick several
   pages: click beside it to close it. The page on the right says *hosting on …
   as* you *(admin)*, and lists who is here: only you.

   ![The People page of the hosting window: the invitation, one user
   connected](../images/tutorial/tutorial-people-hosting.png)

5. Beside **Invitation** click **Copy**. The invitation is a line that begins
   with `ohl://`.

## Join it from a second window

1. Start OHL-Design a second time, the way you started the first. (The
   installed application on a Mac opens only once by itself: open the program
   **Terminal**, type `open -n -a OHL-Design` and press Enter.) The start page
   comes up.
2. Click **Connect to…**.
3. Paste the invitation into **Invitation**.
4. Under **User name** type **reviewer**. Your own name is taken: you are
   already in the project with it, in the first window.
5. Under **What it leads to** appears *A project someone shares: it opens
   whole*.

   ![The Connect to window: the invitation pasted, the user name reviewer, and
   what it leads to](../images/tutorial/tutorial-connect-to.png)

6. Click **Connect**. Your line opens in the second window too. In the first
   one, the People page now lists **reviewer**, a designer.

## Change something

Put the two windows side by side.

1. In the **second** window click structure **T5**, in the 3D view or the
   profile.
2. In **Properties** click the number after **z**, type **516.4** and press
   Enter. That is 10 m above the ground: nobody would build it so, but it is
   easy to see. Click **Move**. Properties now shows two heights: the **base** of
   T5, *516.400 m*, and the **ground under it**, about 10 m lower.

   ![The second window: T5 raised, the wires in the profile go up to
   it](../images/tutorial/tutorial-second-window.png)

3. Look at the **first** window, without touching it. T5 is raised there too,
   and the wires are calculated again; the status bar says that it was
   *Reviewer*. The People page says what the reviewer has selected:
   *structure T5*.

   ![The first window: the same change, and the reviewer on the People
   page](../images/tutorial/tutorial-people-two.png)

4. In the **second** window choose **Edit › Undo**. T5 goes back to its place
   in both.

## Stop

1. In the **first** window choose **File › Stop hosting**. It names who is
   still connected.

   ![The Stop hosting window: one other user
   connected](../images/tutorial/tutorial-stop-hosting.png)

2. Click **Stop hosting**. The project opens again as an ordinary file, with
   everything both of you did.
3. The second window keeps its copy, but nothing can be changed in it any
   more. Close it.

## What you should see

Your line as before: T5 stands where it stood. **Versions › History ›
Operation log…** lists the move and its undo with the name *reviewer*.

> **If Start hosting says *address already in use*:** another program has the port,
> or OHL-Design already hosts something. Type **0** in **Port (UDP)**: any
> free one is taken.

> **If the second window says *no answer in 20 s*:** check that
> the first one still hosts (its People page says so). A firewall may stand
> between them; allow OHL-Design in it.

> **If the second window says that a name is *connected already*:** use
> another one than in the first, such as *reviewer*.

> **If you do this chapter a second time:** the project knows *reviewer* now,
> and the general invitation no longer lets that name in. On the People page
> type *reviewer* beside **Personal invitation for**, click **Copy it**, and
> paste that one.

<details>
<summary>Why it works this way</summary>

There is one project file, on the hosting computer. Every change, from
anyone, goes to the server, which checks it, writes it into the file and
sends it to all. So nobody works on an old copy, and there is nothing to
merge. The second window has a copy of its own only to calculate and to draw.

Undo is each person's own: it takes back your last change, never somebody
else's. While you have a structure in the Move window, the others cannot
change it.

An invitation is a key. This one lets in whoever has it and gives a new
name, so give it only to people you want in the project. A name the project
already knows needs its own **personal invitation**, so nobody comes in under
somebody else's name.

</details>

## With others, on their own computers

The steps are the same: you host, they join with your invitation. Their
computers have to reach yours, in the same office network for example.

For a server that is always there, with many lines and with rights for each
person, there are networks: [A network from nothing to the first
merge](../user-guide/first-network.md) goes from an empty database to the
first approved change. That one does need a database.

Read more: [Server mode](../user-guide/server.md),
[Connecting to a project or a network](../user-guide/connect.md),
[Versions, branches and reviews](../user-guide/versions.md).

Back to the [tutorial's contents](index.md).
