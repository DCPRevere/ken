# Ken's ideas in Lean and Bend 2

A feasibility note. Short answer: **yes, both, but as different things.**
- In **Lean 4**, Ken becomes a verified checker. You can also state theorems about every story of a given shape.
- In **Bend 2**, a story's expectations become laws (`LAWS.bend`), and the checker runs fast and in parallel.

Nothing here has been built or run yet. The code sketches are untested.

## What would carry over

Ken is about 17,600 lines of Rust, but its core is small and mathematical:

| Ken concept | What it is formally |
|---|---|
| facts, slots, valuations | a finite assignment `Slot → Value` |
| possible worlds, `seen by`, `hiding` | a Kripke model: worlds, valuations, one relation per agent |
| actions, appearances (`as`), secret seeing | event models: the product update of dynamic epistemic logic |
| `knows`, `believes` | modal operators over the relation |
| contraction | partition refinement down to the bisimulation quotient |
| persons vs logicians, revision | an *algorithm*: drop the fewest recent beliefs until the model is consistent again |
| expectations | formulas that must hold at a step |
| `telling:` and the reader | one more agent, whose view is replaced chapter by chapter |

The first six rows are standard logic and easy to define in either language. The revision rows are the hard part: Ken defines them by procedure (trial and error, recency order), not by an axiom. A port would define revision as a function. Proofs would then reason about that function.

## Lean 4: three possible libraries

1. **Semantics as a spec (`Ken.Semantics`).**
   - Define Kripke models, event models, the product update and the truth of formulas.
   - Prove the standard facts: the update preserves bisimulation, and contraction doesn't change any formula's truth.
   - The only prior work found is a Lean 3 formalisation of public announcement logic ([arXiv 2012.09388](https://arxiv.org/pdf/2012.09388)). Its reduction axioms and S5 completeness would need porting to Lean 4.
2. **A certificate checker (recommended first step).**
   - Ken stays the fast engine and gains a `--certificate` output: the model after each step, plus the scenarios used.
   - A small Lean program, proved correct against (1), re-checks each step and each expectation.
   - The question "is this story coherent?" would then rest on the Lean kernel plus a few hundred lines, not on 17,600 lines of Rust.
   - Checking a 4,000-world step with `native_decide` is feasible. With kernel `decide` it probably isn't.
3. **Theorems over families of stories.** This is something Ken can't do at all today.
   - Ken checks one story at one size. Blue Eyes is checked for the sizes the tests try.
   - In Lean you can prove it for every *n*: "on night *n*, all *n* blue-eyed islanders leave."
   - You can also prove facts about plot devices, e.g. "a lie told privately to Cat never changes what Ann believes."
   - This is the deepest payoff for the dense, provably coherent genre: proving a pattern is coherent once, rather than checking each story that uses it.

Sketch:

```lean
structure Model (W A V : Type) where
  val  : W → V                 -- each world's valuation
  rel  : A → W → Finset W      -- who can't tell which worlds apart
  real : W

inductive Form (A P : Type)
  | atom    : P → Form A P
  | neg     : Form A P → Form A P
  | and     : Form A P → Form A P → Form A P
  | believes : A → Form A P → Form A P

def holds (m : Model W A V) (sat : V → P → Prop) : W → Form A P → Prop
  | w, .atom p      => sat (m.val w) p
  | w, .neg f       => ¬ holds m sat w f
  | w, .and f g     => holds m sat w f ∧ holds m sat w g
  | w, .believes a f => ∀ v ∈ m.rel a w, holds m sat v f

-- the product update, with event models in the same shape
def update (m : Model W A V) (e : EventModel E A V) : Model (W × E) A V := …

theorem private_lie_unseen (m) (h : Cat ≠ Ann) :
    beliefs (update m (privateTell Bob Cat φ)) Ann = beliefs m Ann := …
```

## Bend 2: laws are expectations

Bend 2 ([bendlang/bend](https://github.com/bendlang/bend)) has "Python + dependent types" syntax. Its `law` declarations must be proved by a matching `def`, and `bend PROOF.bend` is the gate. That maps neatly onto Ken:

| Ken | Bend 2 |
|---|---|
| a story file | a module of `type`s and `def`s |
| `expect at e3: Cat knows has_key(Ann)` | `law cat_learns: {Story.check_at(e3, …) == True{} : Bool}` |
| `ken check` passes | `bend PROOF.bend` prints ALL PROOFS CHECK |

- **Proofs on a finite story are just evaluation.** The proof is `{==}`: the checker runs the model and compares. Bend's checker claims to be very fast, which makes this practical.
- **The product update is parallel by nature.** Every (world, event) pair is independent, and Bend spreads divide-and-conquer over every core or the GPU.
- **`--verdict`** re-checks Bend proofs with a small kernel that is itself proved in Lean, which is a neat bridge to the Lean plan.
- **Caveats:**
  - Bend 2 is young (2026) and does almost no type inference, so the code is verbose.
  - Its affine-by-default variables need `+` or `is Data` for the shared valuations Ken relies on.
  - It has no tactics, so general theorems (the Lean option 3 kind) would be hard work.

Sketch (untested; syntax from the Bend 2 guide):

```python
import Base

type Agent is Data:
  Ann{}
  Bob{}
  Cat{}

type World is Data:
  W{has_key_ann: Bool, door_open: Bool}

# one model: worlds, and who can't tell which apart
type Model is Data:
  M{worlds: List<World>, rel: Agent -> U32 -> List<U32>, real: U32}

def Story.at_e3() -> Model:
  ...   # start model, then the product update for e1..e3

law cat_learns:
  {Ken.knows(Story.at_e3(), Cat{}, Ken.has_key(Ann{})) == True{} : Bool}

def Laws.cat_learns():
  {==}   # true by computation
```

## Recommendation

1. **Ken certificates and a Lean checker.** This makes "provably coherent" literal without slowing Ken: the semantics in Lean (a few hundred lines) plus a JSON certificate from Ken. Weeks, not months.
2. **Then a Ken-to-Bend 2 back end** (`ken export --bend`). It would emit each story's model as Bend data and its expectations as laws. It's cheap once the certificate format exists, and it lets an AI write stories against `LAWS.bend` the way Bend intends.
3. **Lean theorems about plot patterns** (lies, secret watchers, closed loops) as the long game. That is the "library of plot devices proven coherent" a universe like ~/doc/lit could build on.

Revision is the open design question for all three. It should be written down as a definition (the minimal set of recent beliefs dropped, by recency), separate from Ken's search, so the provers have something to check against.
