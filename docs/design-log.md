# Ken — revision log

## v0.1 → v0.2
- Removed `audience` and `telling`. The reader and narrator are ordinary agents, and a telling is a second **world** whose events are `tell`s about the first.
- Added time to formulas (`φ at e`). Unchanging facts need no time.
- Collapsed the 11-row observation table into **views**: `seen by: X`, `as <event>`, `hiding <part>`.
- Truthful speech is no longer special. `announce` is an action whose precondition is `x knows content`.
- Dropped `(lie)` and `(lost)`. A lie is just an `expect`. A lost message is an event nobody sees.
- `start` became the first event, so it uses `seen by` like everything else.
- Added `deducible by` and `possible for`. Fair-play checks became generic.
- Persons model other minds through the known `seen by` rules, as Sabre does. Sally–Anne needs this.

## v0.2 → v0.3 (self-review findings)
1. **Bug: second-hand events didn't teach anything.** The reader *believes* `e4` happened but didn't see it, so testimony about `e1` inside `e4` never reached them. Fix: beliefs come from any event the agent **believes happened**, whether seen or told. Testimony is no longer a separate source. There are now 3 sources, not 4.
2. **Bug: the override rule broke the puzzles.** v0.2 said observers don't know about event-level `seen by`. But Blue Eyes and Cheryl *need* everyone to know who saw what. Fix: whoever sees an event knows how everyone else saw it. Added `secretly` for eavesdroppers, the one case where that should not hold.
3. **Bug: when do rule-triggered actions happen?** `at night(k)` was ambiguous about whether the leaving had occurred yet. Fix: triggered actions are part of the triggering event.
4. **Gap: "not seeing is seeing" wasn't defined.** Fix: each possible world produces its own version of an event. An agent drops every world whose version they would have seen differently.
5. **Trust was a world fact that nobody could believe.** Fix: `fact honest(Agent) = true`. A person trusts x unless they believe `not honest(x)`. Distrust is now an ordinary conclusion, and lies are checkable against the truth.
6. **View conflicts were unspecified.** Fix: a new view replaces an old one if it contains it (seeing more of the same event). Otherwise it is a conflict the author must resolve.
7. **`Tale.B` everywhere was noise.** Fix: `world Reading about Tale` makes Tale's names visible, and expects live inside the world they concern.
8. **Inconsistencies:**
   - One-line action forms → block form only.
   - Three quantifier spellings → `all` / `some` in formulas, `every` in selections.
   - `agent X : sees all of Tale` overloaded the mode slot → `agent X sees all of Tale`.
9. **Blue Eyes expects were informal prose** ("nobody leaves before…") → rewritten as formulas. Added `<=>`.
10. **Undeclared types** in Cheryl (`Month`, `Day`) → declared.

## v0.3 → v0.4 (second review)
1. **`clings to` was the only belief verb that wasn't a conclusion.** Folded into conclusions: `A concludes φ because … despite <source>`. Clinging is just a conclusion that names the evidence it ignores. One fewer construct, and the checker can verify that the ignored evidence exists.
2. **`always`** was redundant with `throughout start .. end` → removed. Added the time point `end`.
3. **`parameters`** → `given`, which reads naturally.
4. **Narrator identity** (`is Tale.Sheppard`): semantics stated. The narrator starts with that character's beliefs at `Tale.end`.

## v0.4 → v0.5 (final read-through)
- **Found:** an omniscient, honest narrator telling `e1 as seen by A` looked like a lie. Fixed by stating that a focalised telling conveys *A's view*, and that a partial view is incomplete, not false.
- Keyword table completed (`where`, `everyone`, `is`, `sees all of`, `for … in`).

Stopping here. The remaining open questions need your judgement or real use, not more desk review.

## v0.5 → v0.6 (time travel)
- New principle 8: memory follows the person, not the clock.
- **Segments** (`Ada#2 is Ada#1 at e9`) reuse the narrator's `is … at` form. Others see the person, not the segment, by default.
- **`revises … from`** builds a new world that shares history up to a point.
- **`time travel: overwrite | branching | fixed`**: one switch decides which history is real. The rest of the model is unchanged.
- New checks: bootstrap paradox (error), memory drift (warning). New formula `A saw e` / `A saw B` for "meeting yourself" and alibis.
- Example "The Box" (Primer-style, original) and a bootstrap error case.
- Self-review fixes: the race now reveals the winner through `needs` (seeing an event teaches its preconditions). Replaced the undefined `exists` formula and the removed `always`.

## v0.6 → v0.7 (classic stories as tests)
Writing Othello, Much Ado, Oedipus, Joseph and Rashomon exposed places where persons broke instead of revising. All six fixes follow one idea: **persons revise, logicians don't.**
1. Trust lost is retroactive: concluding `not honest(x)` withdraws x's testimony and what rested on it (Othello, Oedipus).
2. Testimony that contradicts what you know about something fixed is ignored (Hero at the altar).
3. Surprise about something changeable means it changed unseen (the handkerchief in Cassio's room; Hero unveiled).
4. Later conclusions set aside earlier testimony (Don Pedro after Borachio's confession).
5. Conclusions about another's beliefs (`Hero concludes Claudio believes …`).
6. A conflicting account of an event is accepted when the author resolves it with a conclusion, as the spec already said (the shepherd's account of the crossroads).
Also: the contradiction handler now drops the conclusion that actually caused the contradiction, not just the newest.

## v0.7 → v0.8 (closing the gaps)
Everything on the gaps list from v0.7, in one pass:
1. **Motives**: `wants`, `no longer wants`, `so that`. Errors for unwanted purposes; warnings for knowingly undoing your own want; notes for plans that haven't worked.
2. **Seeing**: `secretly except` (the gulling in *Much Ado* now needs no workaround); `may happen unseen` for logicians; `suspects` as a loose belief.
3. **Questions**: `ken why` (counterfactual: remove each source and re-run), `ken who`, `ken whatif`, `ken suggest`.
4. **Space and time**: `@` clock times and `distance`; the checker pins each person's place at the timed events they take part in.
5. **Revision**: one rule, by recency, for conclusions and testimony together. Forgetting facts and events. Announcements count as testimony for persons.
6. **Engine limits**: rules trigger rules; narrators can tell about another world's `start`; `saw`, `wants` and `suspects` inside beliefs are now errors instead of silently wrong answers (`ken-draft`'s first test exposed this).
7. **Tooling**: `ken timeline` (text and HTML), Vim/Neovim support, `scripts/ken-draft`, a warning for `seen by: A, B as …`, multi-line `effect:`, and `at(...)` usable as a fact name.

Not done, on purpose: probabilities (they would need a different engine), attention limits, an LSP server (Vim's quickfix covers inline errors), characters reasoning about travel time.

## v0.8 → v0.9 (libraries)
- `use NAME`, `use "file.ken"`, `use … as x`. Library names are prefixed (`space.go`); names a library doesn't declare are the model's to supply, and a missing type is reported by name.
- `std` is now a real file (`src/lib/std.ken`): `honest`, `tell`, `announce`. Still always loaded, without a prefix.
- Travel moved out of the core: `distance` is gone; the built-in `space` library provides `at`, `distance` and `go`, and switches the travel check on.
- `invariant:` so libraries (and models) can state what must hold at every step.
- A saying is now any action with a speaker and an untyped `content`, not just `tell` and `announce`, so libraries can add their own (`examples/lib/court.ken`).
- Found on the way: people now take public sayings as testimony, which the symbolic engine doesn't model, so it hands such worlds to the explicit engine.

## v0.9 → v1.0 (Master and Commander)
Modelling the film showed wrong models passing. The principle adopted: **the author asserts the psychology; Ken checks the information.** Reasons, conclusions and who is persuaded are the author's to state. Ken checks the character could have held them.
1. **Reasons for acting must be in the actor's head.** `because φ` on an event now means the actor believes φ, unless φ is already about the actor's own mind. Someone else's suspicion, want or sighting is an error. Before, `because Hollom suspects …` let Aubrey act on a suspicion he couldn't know of.
2. **Grounds for conclusions.** Already checked: cited events were seen or heard, and cited beliefs are held. New: a warning for a conclusion with no `because`. Tried and dropped: a check that cited events "bear on" the conclusion through the facts they mention. It flagged 22 sound conclusions (Claudio at the window, Othello's handkerchief), because the link between event and conclusion is usually the character's own reading, which is psychology.
3. **Watching.** `A watches f`: A sees f's value after every step, and a person who expected otherwise notices and assumes an unseen change. The raft now matters: without it, the French captain sees the lights go out.
4. **Appearances.** An action's later `seen by` lines refine earlier ones and may use `as`, so what an action looks like can depend on facts (a disguised ship looks like a whaler). Evaluated per possible world.
5. **Who is who.** No new machinery: roles are agent-valued facts, and `fact captain: Agent in A, B` (already in the parser, now documented) keeps the candidates few. With all 9 agents as candidates the example took 73s; with 3, 1.5s.
6. **Shared views.** `seen by: (A, B, C) hiding x`.

Still open: the watcher's observation is private (others don't know what they saw), and observers named in an appearance can't see through it.

## v1.0 → v1.1 (for agents)
- `ken mind FILE AGENT [--at EVENT]`: what one character has in mind at each step, for writing a scene from their point of view. "What they think others believe" is filtered to the news: where they think someone differs from them, or misjudge what someone believes. Without the filter, a deceived character "thinks" everyone shares each of their mistakes, which buries the one line that matters (the French captain thinks his secret is safe; Aubrey knows).
- `--json` on every command, so an agent can read results without parsing prose.

## v1.1: the first trial (an original murder mystery)
Writing *Low Water at Fallow Hythe* (`examples/low_water.ken`) from scratch, with `ken mind` open while drafting scenes.
- **Fixed: an account of an event didn't change the listener's beliefs.** Agnes told the Inspector she saw "Tobias" on the terrace; he got her view of the event but didn't believe Tobias had been there. Listeners now take on the plain effects of accounts they accept, and these survive the model being rebuilt after a retraction or new distrust.
- **Fixed: a false warning** on `seen by: x, A` followed by `seen by: every a where … as …`.
- **Lesson: the culprit is a role, not a flag.** `guilty(x) = false` known at the start leaves no room for suspicion, and "somebody did it" can't be revised into "one of these four". `fact murderer: Agent in A, B, C, D`, hidden at the start, works, and elimination falls out of it: the Inspector knows it's Clara once the other three are cleared.
- **Lesson: ground suspicions in beliefs.** `Rook suspects murderer = Tobias because n3` passed even with the disguise removed. `because Rook believes on_terrace(Tobias)` fails as it should.
- **Open:** the reader doesn't learn from dialogue; testimony about the past; announcing a private conclusion doesn't make it common knowledge; nested revision (a character thinks another's mind broke when that person was merely surprised).

## v1.1: the second trial (a closed time loop)
*The Second Hand* (`examples/second_hand.ken`): a fixed loop, `space` travel times, double disguise, secret and `secretly except` sightings, retroactive distrust, a reader world. Five engine gaps, all fixed with tests (`tests/fail/traveller_memory.ken`, `tests/fail/mixed_needs.ken`):
1. **A traveller had no memory of the hours before they arrived.** Vera#2 knew who did it but not where anyone was at ten o'clock, so the first thing she saw was "impossible". A segment now sees what its earlier self saw, secretly, until the first event it takes part in.
2. **Carried beliefs were treated as things seen.** Vera#2 could never stop believing Fenn guilty. They are now conclusions she can give up, fewest first, with a note for each.
3. **"Vera climbed the stair" contradicted "I climbed the stair"** for the Vera who climbed it, and for the narrator. Accounts that differ only in which segment they name are the same event; the one that tells segments apart is kept.
4. **A surprise precondition mixing a told fact and a changed one broke the person.** (`search_darkroom` needs `kept_cyanide and jar_empty`.) The changeable parts are now news of change; the rest still filters.
5. **Trust never came back.** Fenn decided Vera was honest after all, but still ignored what she said. Believing `honest(x)` now restores trust for later testimony.
Also: a reading world can now say `honest(Pell)` about a tale's character (std facts exist in both worlds; a foreign agent's name picks the tale's).
- **What Ken caught:** removing Pell's sighting, the swap behind Vera's back, Vera#2's watching or Fenn's glimpse of her each fails the check. Letting Vera's suspicion come only from a note in her own hand gives a bootstrap paradox.
- **Cost:** about a minute. The loop runs the world several times, and each revision rebuilds from the start.
- **Open:** the bootstrap check doesn't follow causal loops that only shape evidence (here Vera's visit is why Fenn missed the nightcap, which is part of why she suspects him).

## v1.1: trials three and four
*The Hour of Her Death*: one evening rewritten four times (`time travel: overwrite`), with `space` travel times deciding the ending. It was too simple to need Ken and has been retired in favour of *Two Bells* (below). *A True Account* (`examples/true_account.ken`): a first-person narrator, a second narrator for the postscript, and a logician who reasons from a rule that didn't fire.
- **Fixed: a world couldn't revise a world that was itself a revision.** The copied timeline and the world's own were searched separately. They are now one timeline, and a traveller who arrived after the cut is left out of the new history.
- **Fixed: a belief naming a person didn't survive the journey.** `killer = Hugo`, carried from one world to the next, still named the old world's Hugo, so the traveller's beliefs were contradictory from the start. Values are now mapped by name, like arguments.
- **Fixed: a traveller had no place in a revised history.** The copied `start` was written before they existed. Their unset facts now start as their earlier self's.
- **Memory drift is one warning per traveller**, listing the events, instead of one per event (16 warnings became 3).
- **New: first-person narrators.** `agent Narrator is Tale.Julian at e9` starts with Julian's views of the tale and his beliefs about it. Honesty is checked against them (preconditions now see the frame world's beliefs about the tale). Plain statements about the tale (`tell(Narrator, Reader, killer = Julian)`) go into the listener's beliefs about the tale, and a reader who later concludes otherwise sets them aside.
- **Fixed: hearing a partial account of something you saw more of was a contradiction.** It now tells you nothing new.
- **What Ken caught:** a narrator's lie; a narrator telling what he never saw, or another's view he couldn't know; a bridge table with a gap in it (Hale can no longer convict); sending for the priest an hour late (the ride can't be done); Mara never coming to trust the doctor (the next two evenings fall apart).
- **Open:** a person who hears a rule-triggered action without seeing its trigger breaks rather than revising (seen when the dog barks). *Fixed in v1.2.*

## v1.2: trial five, two travellers in one loop
*Two Bells* (`examples/two_bells.ken`): a closed loop with two travellers whose knowledge feeds each other. The victim comes back and is killed by his wife, who has come back to save him; each went because of what the other's later self said or did.
- **Fixed: hearing a rule's bell broke people.** A person who hears a triggered action without its trigger now assumes an unseen action set it off. It costs a lot: each bell multiplies what everyone imagines, so the example writes its bells as appearances instead (about 15 s rather than over 10 minutes).
- **Fixed: a traveller who saw that what they brought back was wrong broke.** Only their own conclusions could make them give it up. Now what they see can too (Cressida, striking the man she thinks is the maid, gives up "the maid did it").
- **Fixed: a paradox spread over two travellers went unnoticed.** Each was checked with only their own actions removed, so if Ada learned the code only from Ben's later self and Ben only from Ada's, both passed. Grounding is now repeated with the others carrying only what is grounded, and an honest teller passes on only what they believe in that run.
- **What Ken caught:** the two-traveller paradox (if Cressida learns the door works from Silas rather than from the handkerchief); no binding of the hand (her realisation and then his knowledge lose their origin); an unbroken window (no glass to cut his hand on); the walk from library to back stair a minute too fast; no warning in the gallery (he has no reason to go); no suspicion of the maid; a lit library; no gallery window.
- **Speed:** a run that revises by recency replays history once per belief it might keep. That is the main cost now.

## v1.3: limits, and the whole of The Expanse
*The Expanse* (`examples/expanse.ken`): all nine novels as one world, twenty people, about ninety events. New command `ken limits`: for each person and step, what the story forces them to know, what they could work out, and what they cannot know, about facts and about each other's beliefs.
- **Fixed: hearing a false claim taught a knowing listener nothing.** Dresden heard Holden blame Mars and still didn't think Holden believed it, because a person ignores testimony that contradicts what they know, and with it the fact that the speaker said it. A trusted speaker is now taken to believe what they say. (`tests/fail/limits.ken`)
- **Fixed: thinking someone had changed their mind made their mind contradictory.** If A thought B believed the opposite of a changeable fact, `A concludes (B believes φ)` emptied B's worlds. It now means B saw it change.
- **Fixed: `deducible by` could see contradictions that weren't there.** Its replay forgot who had had to revise along the way, so nested people broke and then "believed" everything. Runs now keep their revision state, and replays use it (less the person's own conclusions).
- **Fixed: a warning about `as` across separate `seen by` lines.** Each line is now linted on its own.
- **Scale:** hiding seven facts at `start` gave 192 starting worlds, 4,000 later, and a run of over two minutes. Five of the secrets became backstory events seen by the few who know (persons assume nothing unseen happened, so everyone else takes the ordinary view): 12 starting worlds, about 350 at most, and about a second. Hide at `start` only what people genuinely wonder about.
- **Open:** a person who works a fact out (`concludes`) doesn't infer that whoever must have seen it happen knows it; the example says so with a second conclusion.

## v1.3: speed
Same results, measured on every story (the slow test set compares each with the replay cache off). Second Hand 68 s → 7.5 s, Two Bells 14.5 s → 2 s, Low Water 7 s → 0.6 s; the fast test set 92 s → under 1 s.
1. **Replays resume.** Revision replays the story from the start for each belief it tries to keep. The model after each step is now kept, keyed by everything that shapes the replay up to that step (conclusions left out, testimony set aside, who revised when, and so on; distrust counts only from the speaker's first saying). A replay starts from the latest step it shares with an earlier one.
2. **Scenarios are interned** in the product update, so each is hashed once rather than three times per successor world.
3. **Successor lists are shared.** Worlds an agent can't tell apart share one list (`Rc<[u32]>`); the product update builds each distinct list once, and contraction refines on list identities instead of re-reading every edge. This was the big one: relations were dense (about 270 links per world).
4. Smaller: a fast hasher (Fx) for internal maps, valuations shared when an update leaves them unchanged, no model copy when nobody spoke.
- **Not done:** beliefs carried back by a traveller apply from the start, so trying to keep one still replays everything. Applying them later would be faster but might change results.

## v1.3: A Song of Ice and Fire
*A Song of Ice and Fire* (`examples/ice_and_fire.ken`): the five published novels as one world, thirty-three people, about fifty events, under half a second. Two secrets open at the start (who is honest); the rest are backstory seen by the few who know.
- **Fixed: someone who already knew a secret broke in other people's minds when it was announced.** Bran knew the queen's children were Jaime's; Jon thought he didn't. When Stannis proclaimed it, the real Bran wasn't surprised, so he never had to assume an unseen change, and Jon's picture of Bran (who should have been surprised) was left with no worlds at all. A person imagined by someone else now treats an impossible reading as news of an unseen change, as a real person does. (Real people are still found by trial, so their notes are unchanged.)
- **Fixed: `ken limits` labelled a belief by whether it was true when first seen.** "Littlefinger knows the catspaw was nobody's" stayed "knows" after Joffrey sent one. Right and wrong beliefs are now separate rows.
- The limits view shows what the books leave implicit: once Sansa learns Littlefinger lies, she can no longer know that Olenna poisoned Joffrey, since only his word told her ("could from s14": only her own conclusion stands in the way).

## v1.4: tools for writing
Six commands: `reader`, `how`, `weave`, `init`, `fmt`, `watch`.
- **`telling:` and `ken reader`.** A story's telling (chapters, each through one character's eyes) is now part of the language, and the reader is a person in the world who sees what each chapter shows. The Defender already modelled a telling as a second world with a reader in it; that stays for tellings that lie or comment, while `telling:` is the light way for the common case, a story told out of order through viewpoint characters. The reader replays once per chapter, so a late flashback reshapes what earlier chapters meant. Two kinds of wrong belief matter to a writer and are told apart: **unaware** (only what anyone would assume, nothing told bears on it: a reveal is coming) and **fooled** (something told led them there: a twist is coming). Ice and Fire told through its point-of-view chapters: the reader is fooled about the dagger until Tyrion's chapter and about Jon Arryn until Sansa's, knows of Renly's shadow while nearly everyone blames Brienne, and never learns Jon's mother.
- **`ken how`** generalises `suggest` from failing expectations to any question, adds the moment just before an event, weeds out tellers who couldn't honestly say it, cuts action candidates to those involving the people asked about when there are too many, runs in parallel, and when nothing is clean says what each working candidate breaks (for Jon's parentage: the story's own expectation that he never learns it).
- **`ken weave`** is the first step to one universe of stories. Same names, same things; shared event labels stitch timelines. Clashes stop it (two unrelated stories collide on labels like `p1`, which is right: the author must say which events are the same). Then the woven story is checked, so each story's expectations are tested in the shared world.
- **`ken fmt`** works on lines, so comments survive, and refuses to write unless the result lexes to the same tokens. That check caught a real bug on its first run: `#` in a traveller's name (`Ada#2`) isn't a comment.
- **Open:** the reader is a person, so "unaware" leans on the person's habit of assuming nothing unseen happened; a reader who suspects (a genre-savvy one) would need a logician-style reader. `weave` matches events by label only, not by meaning.


## v1.5: In the Pale Moonlight, and more speed
*Star Trek: Deep Space Nine*, "In the Pale Moonlight" (`examples/pale_moonlight.ken`), told as Sisko's log: the closing entry first, then the flashback. Two disguises carry it: the bomb is seen by everyone else only as an explosion, and the planted rod is heard by the Romulans as a Dominion recording. The reader learns at the second log that Sisko lies and the rod is forged, and at the last that Garak killed Vreenak and Tolar; the Romulans never do.
- **Speed, same results** (checked command by command on every story against the previous build, and with the replay cache off): Second Hand 8.4 s → 7.2 s, Two Bells 2.6 s → 2.2 s. Done by:
  - a valuation hash costing one word per value;
  - scenario hashes worked out once, with a same-pointer shortcut for equality;
  - slots found by position (mixed-radix over the parameters' domains), not a string-keyed SipHash lookup.
- **Fast tests:** 1.27 s → 0.8 s. The tests that ran several commands in a row now run them at once.
