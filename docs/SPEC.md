# NHSP grammar specification (version 0.1)

This is the complete grammar of Nex Hunter Sky Portal. It is written so that a person or an AI tool can
produce correct NHSP from it alone. The design rule is: **every idea has exactly one spelling, and no rule
has exceptions.**

## 1. Files and lines

- Source files end in `.nhsp` and are UTF-8.
- One statement per line. There are no semicolons.
- A block is the lines indented under a line that opens it. Use spaces (2 or 4); a tab counts as 4.
  A block ends when the indentation returns to an earlier level. Each level must line up exactly.
- Inside `( )`, `[ ]` and `{ }`, a statement may continue over several lines.
- Comments start with `--` and run to the end of the line.

## 2. Words

Reserved words (never usable as names):

```
let var set to if else while repeat times forever for each in give fail stop skip show check when
otherwise attempt expect window thing choice test use allow and or not is yes no nothing me until can by
```

The words `true false null return fn def function class elif` are also refused, with a hint pointing to the
NHSP word (`yes`, `no`, `nothing`, `give`, `to`, `thing`, `else if`).

Names: start with a letter or `_`, then letters, digits or `_`. Letters from any script are allowed.
By convention, variables and actions use `lower_snake_case`; kinds (`thing`, `choice`) and their options use
`CapitalCase`.

## 3. Types

| NHSP | Meaning | Examples |
|---|---|---|
| `Number` | whole number (64-bit) | `0`, `42`, `-7`, `1_000_000` |
| `Decimal` | number with a point | `3.14`, `0.5` |
| `Text` | text | `"hello"`, `"Hi {name}"` |
| `Bool` | yes or no | `yes`, `no` |
| `List of T` | ordered values | `[1, 2, 3]`, `[]` |
| `Map of K to V` | keys to values (K is Number, Text or Bool) | `{"tea": 40}`, `{}` |
| `Maybe T` | a T or `nothing` | `nothing`, `some(5)` |
| a `thing` name | a group of fields | `Person(name: "Ram", age: 30)` |
| a `choice` name | one of several options | `Circle(2.5)`, `Point` |

Automatic conversions (the only ones):
- A `Number` is accepted where a `Decimal` is wanted.
- A value of type `T` is accepted where `Maybe T` is wanted.
- `+` with `Text` on either side joins the other side as text.
- `/` always gives a `Decimal` (`7 / 2` is `3.5`). Use `.round()`, `.floor()` or `.ceil()` for a `Number`.

Everything else must match exactly.

## 4. Grammar

Notation: `NAME`, `TEXT`, `NUMBER` are tokens; `[x]` is optional; `{x}` is zero or more; `NEWLINE BLOCK`
means a newline followed by an indented block.

```
program     = { top_line }
top_line    = function | thing | choice | test | use | allow | statement

allow       = "allow" permission { ("," | "and") permission } NEWLINE
permission  = "files" | "network" | "run" | "environment" | "python" | "c"

use         = "use" "rust" ["crate"] TEXT ["version" TEXT] NEWLINE
            | "use" "python" ["module"] TEXT ["as" NAME] NEWLINE
            | "use" "c" ["library"] TEXT NEWLINE INDENT { header NEWLINE } DEDENT
            | "use" "file" TEXT NEWLINE

function    = header NEWLINE BLOCK
header      = "to" NAME "(" [ param { "," param } ] ")" [ "->" type ] [ "," "can" "fail" ]
param       = NAME ":" type
type        = "Number" | "Decimal" | "Text" | "Bool" | NAME
            | "List" "of" type | "Map" "of" type "to" type | "Maybe" type

thing       = "thing" NAME NEWLINE INDENT { NAME ":" type NEWLINE | function } DEDENT
choice      = "choice" NAME NEWLINE INDENT { NAME [ "(" field { "," field } ")" ] NEWLINE } DEDENT
field       = [ NAME ":" ] type
test        = "test" TEXT NEWLINE BLOCK

statement   = "let" NAME [":" type] "=" expr
            | "var" NAME [":" type] "=" expr
            | "set" place "=" expr
            | "show" expr { "," expr }
            | "if" expr NEWLINE BLOCK { "else" "if" expr NEWLINE BLOCK } [ "else" NEWLINE BLOCK ]
            | "while" expr NEWLINE BLOCK
            | "repeat" expr "times" NEWLINE BLOCK
            | "repeat" "forever" NEWLINE BLOCK
            | "for" "each" NAME [ "," NAME ] "in" expr NEWLINE BLOCK
            | "check" expr NEWLINE INDENT { when } [ "otherwise" arm_body ] DEDENT
            | "attempt" NEWLINE BLOCK "if" "it" "fails" [ "as" NAME ] NEWLINE BLOCK
            | "give" [ expr ]
            | "fail" expr
            | "stop" | "skip"
            | "expect" expr                       (only inside test)
            | "window" expr [ "," "size" expr "by" expr ] NEWLINE BLOCK
            | ui_line                              (only inside window)
            | call                                 (a call whose result is not used)

when        = "when" pattern { "," pattern } arm_body
arm_body    = "->" statement | NEWLINE BLOCK
pattern     = expr | expr "to" expr | expr "until" expr
            | OptionName [ "(" NAME { "," NAME } ")" ] | "some" "(" NAME ")" | "nothing"
place       = NAME | place "." NAME | place "[" expr "]"

ui_line     = "title" expr | "text" expr | "note" expr | "progress" expr
            | "button" expr [ "->" statement ]
            | "input" place [ "," expr ]
            | "slider" place "from" expr "to" expr
            | "checkbox" expr "," place
            | ("row" | "column" | "card") NEWLINE BLOCK
            | "divider" | "space"

expr        = or
or          = and { "or" and }
and         = not { "and" not }
not         = "not" not | compare
compare     = range [ ("is" | "is" "not" | "<" | ">" | "<=" | ">=") range ]
range       = sum [ ("to" | "until") sum ]
sum         = product { ("+" | "-") product }
product     = unary { ("*" | "/" | "%") unary }
unary       = "-" unary | postfix
postfix     = primary { "(" args ")" | "." NAME [ "(" args ")" ] | "[" expr "]" }
args        = [ arg { "," arg } ]
arg         = [ NAME ":" ] expr | NAME "->" expr       (the second form only for list actions)
primary     = NUMBER | DECIMAL | TEXT | "yes" | "no" | "nothing" | "me" | NAME
            | NAME "::" NAME { "::" NAME }            (a path into a Rust crate)
            | "(" expr ")" | "[" [ expr { "," expr } ] "]" | "{" [ expr ":" expr { "," expr ":" expr } ] "}"
            | "button" expr                            (only inside window; yes when clicked)
```

Comparisons don't chain: write `0 < x and x < 10`, not `0 < x < 10`.

`to` and `until` make ranges: `1 to 5` is 1,2,3,4,5 and `0 until 5` is 0,1,2,3,4.

## 5. Text

- Text is written in double quotes on one line.
- `{expr}` inside text inserts any value. Write `\{` and `\}` for real braces.
- Escapes: `\n` newline, `\t` tab, `\\`, `\"`, `\{`, `\}`.

## 6. Names and changes

- `let` makes a name that never changes. `var` makes one that can change with `set`.
- A name can't be made twice in the same function or main part, even in an inner block.
- Function inputs never change. Functions can't see the main part's names; pass values in as inputs.
- Values are copied when passed or stored, so changing one copy never changes another.

## 7. Failure

- An action that can fail says `, can fail` at the end of its header and uses `fail "message"`.
- A call to an action that can fail must be inside `attempt`, or inside another action marked `can fail`
  (where the failure passes upward automatically). The main part counts as `can fail`: an unhandled failure
  ends the program with the message.
- `attempt` runs its block; if anything in it fails, the `if it fails` block runs with the message in
  `problem` (or the name given after `as`).
- Built-in actions that can fail: `read_file`, `write_file`, `append_file`, `list_files`, `delete_file`,
  `fetch`, `run_command`, every Python call, and Python value conversions.

## 8. Permissions

| Permission | Unlocks |
|---|---|
| `allow files` | `read_file`, `write_file`, `append_file`, `file_exists`, `list_files`, `delete_file` |
| `allow network` | `fetch` |
| `allow run` | `run_command` |
| `allow environment` | `env` |
| `allow python` | `use python` |
| `allow c` | `use c library` |

A file used with `use file` can't ask for a permission the main file doesn't have.

Permissions guard NHSP's own actions. Rust crates, C libraries and Python modules you add can do anything,
so the compiler lists them as "outside code" every time it builds.

## 9. Built-in actions

```
ask(question) -> Text            to_text(value) -> Text        some(value) -> Maybe T
random(low, high) -> Number      random_decimal() -> Decimal   wait(seconds)
now() -> Decimal (seconds)       today() -> Text (YYYY-MM-DD)  arguments() -> List of Text
min(a, b)  max(a, b)  abs(x)     sqrt(x) -> Decimal            round(x) -> Number
pi() -> Decimal                  exit(code)                    env(name) -> Maybe Text
read_file(path) -> Text          write_file(path, text)        append_file(path, text)
file_exists(path) -> Bool        list_files(folder) -> List    delete_file(path)
fetch(url) -> Text               run_command(command) -> Text
```

## 10. Actions on values

Called with a dot. Brackets are optional when there are no inputs (`name.length` or `name.length()`).
Every value has `.to_text()`.

- **Text:** `length upper lower trim reversed is_empty contains(t) starts_with(t) ends_with(t) split(sep)
  replace(a, b) to_number to_decimal characters lines words repeat(n)`; `text[i]` is one character.
- **List:** `length is_empty add(x) remove(i) insert(i, x) clear sort first last contains(x) index_of(x)
  sum average max min sorted reversed join(sep) take(n) skip(n) map(x -> ...) keep(x -> ...)
  any(x -> ...) all(x -> ...) count(x -> ...) find(x -> ...)`; `list[i]` with `list[-1]` as the last item.
- **Map:** `length is_empty get(k) set(k, v) has(k) remove(k) keys values`; `map[k]` (stops the program if
  the key is missing; use `get` to be safe).
- **Number:** `to_decimal abs pow(n) is_even is_odd`
- **Decimal:** `round floor ceil sqrt abs pow(x) round_to(places)`
- **Maybe:** `or(fallback) is_something is_nothing`
- **Python value:** `to_number to_decimal to_text to_list get(key)`

Actions that change a list or map (`add remove insert clear sort set`) need a `var`.

## 11. Things and choices

```nhsp
thing Person
  name: Text
  age: Number
  to birthday()
    set me.age = me.age + 1

var p = Person(name: "Ram", age: 30)      -- name every field, or give them all in order
p.birthday()
show p.age

choice Shape
  Circle(radius: Decimal)
  Point
let s = Circle(2.0)
check s
  when Circle(r) -> show r
  when Point -> show "a point"
```

Inside a thing's actions, `me` is the thing itself. An action that changes `me` can only be called on a `var`.

## 12. Outside code

```nhsp
use rust "fastrand" version "2"        -- then: fastrand::i64(1 to 6)
allow python
use python "statistics"                -- then: statistics.mean([1, 2, 3])
allow c
use c library "m"
  to cbrt(x: Decimal) -> Decimal       -- then: cbrt(27)
use file "lib/helpers.nhsp"            -- adds that file's actions, things and choices
```

Values from Rust crates aren't tracked by NHSP's checker (Rust's own compiler still checks them). Values from
Python have their own type with conversions. C functions take and give `Number`, `Decimal` and `Bool` only.

## 13. Errors you'll see

Every compiler message has the form:

```
problem: <what is wrong>
 --> file.nhsp:LINE:COLUMN
  |
3 | the line
  |     ^
  = fix: <how to fix it>
```

The compiler also stops the program safely, with a plain message, when a list position is outside the list,
a map key is missing, a whole number gets too big, or a whole number is divided by zero.
