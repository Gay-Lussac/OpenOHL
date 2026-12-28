# Load cases by a design code

A design code says which load cases a structure is checked for: which
wires pull at the same time, with how much of their pull, the wind on the
body, a wire broken, a wire missing during the building. How many there are
and which depends on **the wires at the structure**: how many, where each
goes, how it is held. A design-code plugin can make them for one structure
standing in a line.

Status: built, in active development (not approved yet).

## From the line to the results

1. **In OHL-Design**, Project › Criteria › Design code…: choose the
   plugin and press **Generate** ([Design codes](design-codes.md)). The line
   gets the plugin's weather cases and load cases. A parameter file is
   needed only when the plugin has no values of its own.
2. Right-click the structure › **Open in OHL-Structure…**. The line is
   solved with the new cases and its values go with the structure: every
   wire at it, with its own direction, and its pull in each case.
3. **In OHL-Structure**, Loads › **Make the load cases…**: look at the
   type proposed, then **Create**.
4. Results › FE results: **Run**.

**One plugin folder serves both applications.** Both read the same plugin
settings: a plugin added or turned on in one is there in the other the
next time it starts.

**The parameter file goes along** (2026-12-22): Generate in OHL-Design keeps
the one it used as `Plugins/<plugin>.toml` beside the structure file, where
this application reads it ([Design
codes](design-codes.md#the-parameter-file-in-both-applications)). Without one
the plugin takes its own values. A structure opened on its own, without a
project, reads the file you put there.

## Make the load cases

Loads › **Make the load cases…** (OHL-Structure). It needs a structure
opened from its place in a line; opened on its own, the window says so.

![The window Make the load cases with an invented design code: the type proposed with its reason, the stages, the cases beyond the code, the number of cases and their list by clause](../images/structure-app/structure-made-cases.png)

| Field | What it does |
|---|---|
| **Design code** | The plugin (a list when several make load cases), with its version. |
| **1. Type of the structure** | Decides which cases the code asks for. The plugin proposes one from the wires and gives its reason; it is yours to confirm or change. |
| **2. Earth wires at the top** | Ticked: at the top of the structure, with the code's cases for an earth wire. Not ticked: it hangs lower and counts as a conductor. Shown where an earth wire ends at the structure. |
| **3. Building stages** | A stage is the wires strung for a time: every case is made for them too. None given: every wire strung at once. The last stage, with every wire, is always made. For each stage: [are the strings of the wires not strung yet hung already?](#are-the-strings-hung-already) |
| **4. Cases beyond the code** | Kinds of cases the plugin adds because the code's own can leave out a worse one. On at first; each kind can be switched off, or all together. Listed apart from the code's. |
| **5. What the code allows** | Reliefs the code allows and does not ask for. Never taken by itself. |

### Are the strings hung already?

*Built, in active development, not approved yet* (since 2026-12-28). In a
building stage some wires are missing. Their strings, counterweights and posts
may hang on the structure already or not. Their weight can balance a part of
the load, so neither is the safe answer by itself.

| Strings of the wires not strung yet | The stage's load cases |
|---|---|
| **not known: both ways** (at first) | Each is made twice, its name ending in *strings hung* and *strings not hung*. Every check takes the worse of the two. The window says how many cases more that is and about how long they take. |
| **hung** | With the strings: their weight and the wind on them, nothing of their wires. |
| **not hung** | Without them. |

- A stage created before 2026-12-28 counts as **not known**. Its cases are made
  again when the structure is opened, and the message says so.
- What you typed over a load, or turned off by hand, stays: it stands in both
  cases. A load typed at a point whose strings are not hung stays in the case
  where they are.
- A point that holds a wire strung **and** one not strung keeps its strings
  either way. The results name it:
  [NOT ON THE SAFE SIDE](structure-load-cases.md#what-hangs-without-a-wire).
- **Some strings hung and some not** is not made. It can be worse than both
  ways: NOT ON THE SAFE SIDE, in the window and in the results, where a stage
  made both ways lacks more than one wire. Turn the points of the missing
  strings off in the load table (0 typed over the row's forces).

Below stand the **number of cases**, how long the plugin took and **how
long a run takes** (measured on the first four cases), what the plugin
leaves out (**NOT ON THE SAFE SIDE** first), and the cases by clause. The
pointer on a case shows what it does. Changing a field makes them again
right away; nothing is created before **Create**.

**The line does not have the plugin's weather cases**: the window says
which are missing and how to add them, and creates nothing. A weather case
of another origin is never taken because its name is alike.

**The line's own load cases that are in them** are not run a second time:
their number is shown, the pointer on it lists them.

## After Create

- The cases run with the structure's own and stand in the Load table. They
  are not edited one by one, so not in the Load case editor's list: change
  the entries in the window instead.
- They are kept **for this place alone**, beside the structure file
  (`<structure file>.<place>.made-cases.toml`), with the plugin, its
  version, its content's hash and your entries. Another place with the same
  structure file has its own. A project keeps the file; an older
  OHL-Design opening the project leaves it out, and Create makes it again.
- **When the line or the parameter file changes they are made again** with the
  same entries, and
  the message says how many are new and how many are gone. Where that cannot
  be done (the line lost a case), the results say **NOT ON THE SAFE SIDE**:
  a wire added since has no case of its own.
- **Another build of the plugin** (since 2026-12-24 also with the same line):
  it may make other or more cases, so those kept no longer count as current
  and the results say **NOT ON THE SAFE SIDE**. They are not made again by
  themselves: look at them in the window and press Create. **Without the
  plugin** nobody can tell whether it still makes the same ones, and the
  results say so in the same way; add the plugin to know. OHL-Foundations
  asks the same: cases of another build are not calculated, those of a
  plugin that is not there are, with this said in the answer.
- **A type is confirmed for the wires that hung there then.** Where the plugin
  proposes another type since (a wire that passed ends here now), or the
  number of wires, systems or sides is another, the cases are still made again
  with your type and run. But the load panels, the window and the results say
  **NOT ON THE SAFE SIDE**, with what was and what is: another type can ask
  for more load cases. Look at the type in the window and create them again.
  The foundation's report says the same. This is seen also when the line
  changed while the structure was closed.
- Load cases you wrote are never touched. **Delete the made cases** in the
  window takes only the made ones away.
- In the results a case and the one that repeats it with the pulls in
  another direction stand **in one line** (*its twin 84 %*); a click shows
  either. A long run shows its progress.

Loads › **Load cases from a design code…** is another thing: it copies a
plugin's cases for a whole line into the structure file as load cases to
edit ([Loads](structure-loads.md#load-cases-from-a-design-code)). They know
nothing of the wires here.

## What it does not do

- One structure at a time. For every structure of a line in one table:
  [Load cases of every structure by a design code](line-made-cases.md) in
  OHL-Design. It writes the same files; one written there while the
  structure is open here is taken over, and the message says so.
- The wires' pulls are the line's, solved case by case: a share of a pull
  is the code's assumption, not a new solve.
  [How the forces are worked out](../theory/structure-loads.md#load-cases-a-design-code-makes-for-each-structure).
- A plugin's own limits are in its notes, in the window and in the results:
  in the window those not on the safe side in red and first, with how many
  cases have them.

See also: [Structure load cases](structure-load-cases.md) (the parts a case
is made of), [Plugins](../development/plugins.md#load-cases-of-a-structure)
(the interface).
