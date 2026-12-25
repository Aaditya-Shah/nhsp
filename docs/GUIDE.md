# A tour of NHSP

Each part below is a complete program you can save as a `.nhsp` file and run with `nhsp run file.nhsp`.
The exact rules are in [SPEC.md](SPEC.md).

## 1. Showing things

```nhsp
show "Hello, world!"
show "Two values:", 42
```

## 2. Names: `let`, `var` and `set`

```nhsp
let city = "Pokhara"      -- never changes
var visitors = 10         -- can change
set visitors = visitors + 5
show "{city} had {visitors} visitors"
```

Changing a `let` name is a mistake the compiler catches before your program runs.

## 3. Numbers and text

```nhsp
let price = 250
let tax = price * 0.13           -- a Number times a Decimal gives a Decimal
show "Total: {price + tax}"
show "Half of 7 is {7 / 2}"      -- 3.5: dividing always gives an exact answer
show "Rounded: {(7 / 2).round()}"
show "Shout: {"hello".upper()}"
```

## 4. Decisions

```nhsp
let marks = 72
if marks >= 80
  show "Excellent"
else if marks >= 60
  show "Good"
else
  show "Keep going"

if marks is 72 and not (marks is 0)
  show "Exactly 72"
```

`is` compares, `is not` checks for a difference. `and`, `or` and `not` combine yes/no values.

## 5. Loops

```nhsp
repeat 3 times
  show "hello"

for each n in 1 to 5          -- 1, 2, 3, 4, 5
  show n

for each i in 0 until 3       -- 0, 1, 2
  show i

var n = 10
while n > 0
  set n = n - 3
```

`stop` leaves a loop, `skip` moves to the next turn.

## 6. Lists and maps

```nhsp
var fruits = ["apple", "mango"]
fruits.add("litchi")
show fruits[0], fruits[-1], fruits.length
show fruits.map(f -> f.upper())
show fruits.keep(f -> f.length > 5)

var stock = {"apple": 12, "mango": 4}
stock.set("litchi", 30)
for each name, count in stock
  show "{name}: {count}"
```

## 7. Functions

```nhsp
to circle_area(radius: Decimal) -> Decimal
  give pi() * radius * radius

show circle_area(2)
show circle_area(radius: 3)
```

Functions start with `to`, list their inputs with types, and say what they give back after `->`.

## 8. Maybe

```nhsp
let typed = "42"
let n = typed.to_number()      -- a Maybe Number: the text might not be a number
show n.or(0) + 1

check n
  when some(value) -> show "Got {value}"
  when nothing -> show "That wasn't a number"
```

There's no `null` in NHSP. A value that might be missing has a `Maybe` type, and you must say what happens
when it's `nothing`.

## 9. Things

```nhsp
thing Player
  name: Text
  score: Number

  to add_points(points: Number)
    set me.score = me.score + points

var p = Player(name: "Asha", score: 0)
p.add_points(10)
show p
```

## 10. Choices and `check`

```nhsp
choice Signal
  Red
  Yellow
  Green

to advice(s: Signal) -> Text
  check s
    when Red -> give "Stop"
    when Yellow -> give "Slow down"
    when Green -> give "Go"

show advice(Yellow)
```

When `check` covers every option, the compiler knows a value is always given back.

## 11. Failing safely

```nhsp
to safe_divide(a: Decimal, b: Decimal) -> Decimal, can fail
  if b is 0
    fail "can't divide by zero"
  give a / b

attempt
  show safe_divide(10, 2)
  show safe_divide(1, 0)
if it fails as problem
  show "Oops: {problem}"
```

## 12. Tests

```nhsp
to double(x: Number) -> Number
  give x * 2

test "double works"
  expect double(4) is 8
  expect double(0) is 0
```

Run with `nhsp test file.nhsp`.

## 13. Files, network and other programs

```nhsp
allow files
attempt
  write_file("hello.txt", "hi there")
  show read_file("hello.txt")
if it fails
  show problem
```

Without `allow files` the compiler refuses to build this program. The same goes for `allow network`
(`fetch`), `allow run` (`run_command`) and `allow environment` (`env`).

## 14. Apps

```nhsp
var name = ""
var dark = yes
window "Hello app", size 400 by 300
  title "Hello"
  input name, "Your name"
  checkbox "Dark mode", dark
  if not name.is_empty()
    text "Namaste, {name}!"
  card
    note "Cards group things together"
    row
      button "One" -> show "one"
      button "Two" -> show "two"
```

The window's block runs every time the screen is drawn, so the text updates as you type.

## 15. Other languages

```nhsp
use rust "fastrand" version "2"
show fastrand::i64(1 to 6)
```

```nhsp
allow python
use python "statistics"
attempt
  show statistics.mean([1, 2, 3, 4])
if it fails
  show problem
```

```nhsp
allow c
use c library "m"
  to cbrt(x: Decimal) -> Decimal
show cbrt(27)
```

## 16. Splitting a program into files

```nhsp
-- main.nhsp
use file "shapes.nhsp"
show square(4)
```

```nhsp
-- shapes.nhsp
to square(x: Number) -> Number
  give x * x
```
