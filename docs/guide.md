# Ken: a guide for writers and their agents

Ken checks stories. You declare who is in the world, what can happen and who sees it, then list what happened. Ken works out what everyone knows and believes at every step, and checks the `expect` claims you make about it.

- `ken check FILE` is the gate. A story is done when it reports `0 failed` and no errors.
- The expectations are the author's intent. An agent may change the timeline to make them hold, but must not weaken or delete them to get a pass.
- The full language reference is `ken guide --spec`.

## A story

```ken
# A key, a lie, and the truth coming out.
agent Ann, Bob, Cat

fact has_key(Agent): bool = false
fact door_open: bool = false

action take_key(x: Agent)
  effect:  has_key(x) = true
  seen by: x                        # nobody else sees it
action open_door(x: Agent)
  needs:   has_key(x)               # an error if false when it happens
  effect:  door_open = true
  seen by: everyone

timeline:
  start:
    honest(Bob) = false
    seen by: Bob
    seen by: every a where a != Bob hiding honest(Bob)
  e1: take_key(Ann)
  e2: tell(Bob, Cat, not has_key(Ann))      # a lie: Cat trusts Bob
  e3: open_door(Ann)                        # so Ann had the key all along
      Cat concludes not honest(Bob) because e2 and e3

telling:
  ch1 (Cat): start, e2
  ch2 (Ann): e1, e3

expect at e2:
  Cat believes not has_key(Ann)
  Ann knows has_key(Ann)
expect at e3:
  Cat knows has_key(Ann)
  Cat knows not honest(Bob)
```

## The ideas

- **Truth and belief are separate.** Actions change facts. People learn only from what they see (`seen by:`) or are told.
- **Not seeing is seeing.** Everyone knows the rules, including who would see what, so missing an event you would have seen tells you something.
- **Views.** `seen by: A as kill(B, C)` gives A a different picture of the event. `hiding x` lets someone see that it happened but not x. `secretly` hides the watcher from the others. An event's own `seen by:` lines replace the action's default.
- **Persons and logicians.** `agent X` is a person: one committed belief per fact, a recorded source for each, trust in what they're told, and revision when the world surprises them. `agent X : logician` keeps every possibility open and believes only what holds in all of them. Use persons for characters and logicians for puzzles.
- **Testimony.** `tell(x, y, φ)` is believed if y trusts x. An honest teller must believe what they say. Anyone is honest unless the story says `honest(x) = false`. Any action whose first parameter is an agent and which has an untyped `content` parameter is a saying, with the same rules.
- **Reasons.** `A concludes φ because e1 and e2` is the author putting a thought in A's head. A must have seen or heard of the cited events. `e5: act(A, …) because A believes φ` is checked: A must believe it just before acting.
- **Knows** means believes, and it's true.

## The loop

1. `ken init story.ken` gives you a starter that passes, or write one from scratch.
2. Add the facts, actions and timeline, then the expectations (the plot's laws).
3. Run `ken check story.ken`. Read each error: it gives a line, a step, and what failed.
4. When an expectation fails:
   - `ken why FILE EVENT "A believes φ"`: what the belief rests on.
   - `ken who FILE EVENT "φ"`: who knows it, who is wrong, and who could work it out.
   - `ken how FILE "φ" --by EVENT`: one event that would make it true without breaking anything.
   - `ken suggest FILE`: single events that would fix each failing expectation.
5. To shape the plot:
   - `ken limits FILE AGENT`: what the story forces a character to know, what they could work out, and what they can't know yet.
   - `ken mind FILE AGENT`: everything in one head, step by step.
   - `ken reader FILE`: what the reader knows chapter by chapter, given the `telling:`. It shows twists, reveals, dramatic irony and mysteries.
   - `ken whatif FILE --drop EVENT`: what changes without an event.
6. `ken fmt FILE` tidies layout. `ken watch FILE` re-checks on every save.
7. Any command takes `--json` and prints one JSON object, for tools.

## Pitfalls

- **Hide at `start` only what people genuinely wonder about.** Each hidden fact multiplies the possible worlds, and with them the time. Secrets that only a few people know are better told as backstory events seen by those few (`p1: poison(Lysa, Arryn)`, `seen by: Lysa, Littlefinger`). Persons assume nothing unseen happened, so everyone else keeps the ordinary view.
- **Names are global and unique.** An action, a constant, a fact and an agent can't share a name. A constant can belong to only one type: if two types both want `nobody`, merge them or rename one (`no_one`).
- **An honest teller must believe what they say.** If a character passes on a secret, give them an event in which they learned it. (Ann can't tell Cat that Bob lied: she never heard the lie.)
- **Who is in the group.** `seen by: A, B as v` gives only B the view `v`. Write `seen by: (A, B) as v` to mean both.
- **`seen by` on `start`** adds up per person across lines: each line hides more from those it names.
- **A conclusion needs `because`.** Without one Ken warns. With one, the person must have seen or heard of each cited event.
- **The reader sees through the chapter's character.** A chapter with `(Cat)` shows only what Cat saw, and as Cat saw it. To let the reader know a secret, tell `start` (or the event) through someone who knows it, or with no one named.
- **Big stories take time.** Over a second usually means too many hidden facts at `start`.

## Telling your agent to use Ken

Put this in `AGENTS.md`:

```
When writing stories with Ken:
- run `ken guide` to learn it (`ken guide --spec` for the full reference)
- state the plot's intent as `expect` blocks; never weaken them to pass
- run `ken check FILE` after every edit; it is the gate
- use `ken how`, `ken limits` and `ken reader` to find what a scene needs
```
