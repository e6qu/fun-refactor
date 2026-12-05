/- A reader for one small, typed Rust fragment. It consumes an entire ASCII file.
   The constructors below give the fragment's operational meaning. There is no
   production parser, extraction result, or benchmark identifier in the input. -/
namespace RustPageSource

open FrPureKernel

private abbrev Tokens := List String
private abbrev Read (α : Type) := Tokens → Option (α × Tokens)

private def digit (c : Char) : Bool :=
  decide (48 ≤ c.toNat ∧ c.toNat ≤ 57)

private def letter (c : Char) : Bool :=
  decide ((65 ≤ c.toNat ∧ c.toNat ≤ 90) ∨ (97 ≤ c.toNat ∧ c.toNat ≤ 122))

private def wordChar (c : Char) : Bool := letter c || digit c || c == '_'

private def wordTail : List Char → List Char × List Char
  | [] => ([], [])
  | c :: tail =>
    if wordChar c then
      let (word, rest) := wordTail tail
      (c :: word, rest)
    else ([], c :: tail)

private def lex : Nat → List Char → Option Tokens
  | _, [] => some []
  | 0, _ => none
  | fuel + 1, c :: tail =>
    if [' ', '\t', '\r', '\n'].contains c then
      lex fuel tail
    else if wordChar c then
      let (word, rest) := wordTail tail
      (lex fuel rest).map (fun tokens => String.ofList (c :: word) :: tokens)
    else
      match c, tail with
      | '<', '=' :: rest => (lex fuel rest).map (fun tokens => "<=" :: tokens)
      | '=', '=' :: rest => (lex fuel rest).map (fun tokens => "==" :: tokens)
      | '|', '|' :: rest => (lex fuel rest).map (fun tokens => "||" :: tokens)
      | '-', '>' :: rest => (lex fuel rest).map (fun tokens => "->" :: tokens)
      | '/', '/' :: _ | '/', '*' :: _ => none
      | _, _ =>
        if ['(', ')', '{', '}', ':', ',', ';', '=', '+', '-', '/', '%', '<'].contains c then
          (lex fuel tail).map (fun tokens => String.ofList [c] :: tokens)
        else none

private def consume (expected : String) : Read Unit
  | token :: rest => if token == expected then some ((), rest) else none
  | [] => none

private def identifier : Read String
  | token :: rest =>
    match token.toList with
    | first :: _ =>
      -- The Rust compiler also checks identifier legality for the whole file.
      if letter first && !["pub", "fn", "i64", "if", "return", "let"].contains token then
        some (token, rest)
      else none
    | [] => none
  | [] => none

private def magnitude (token : String) : Option Nat :=
  if token.toList.all digit then token.toNat? else none

private def atom (names : List String) : Read Term
  | "-" :: token :: rest => do
    let amount ← magnitude token
    if amount ≤ 9223372036854775808 then some (.value (.int (-Int.ofNat amount)), rest) else none
  | token :: rest =>
    match magnitude token with
    | some amount =>
      if amount ≤ 9223372036854775807 then some (.value (.int (Int.ofNat amount)), rest) else none
    | none => (resolve names token).map (fun index => (.bound index, rest))
  | [] => none

-- Each precedence level admits at most one operator. Anything larger is refused.
private def product (names : List String) : Read Term := fun tokens => do
  let (left, rest) ← atom names tokens
  match rest with
  | "/" :: tail => do
    let (right, tail) ← atom names tail
    return (.binary .div left right, tail)
  | "%" :: tail => do
    let (right, tail) ← atom names tail
    return (.binary .rem left right, tail)
  | _ => return (left, rest)

private def sum (names : List String) : Read Term := fun tokens => do
  let (left, rest) ← product names tokens
  match rest with
  | "+" :: tail => do
    let (right, tail) ← product names tail
    return (.binary .add left right, tail)
  | _ => return (left, rest)

private def comparisonOperator : String → Option Operator
  | "<" => some .lt
  | "<=" => some .le
  | "==" => some .eq
  | _ => none

private def comparison (names : List String) : Read Term := fun tokens => do
  let (left, rest) ← sum names tokens
  let operatorToken :: tail := rest | none
  let operator ← comparisonOperator operatorToken
  let (right, tail) ← sum names tail
  return (.binary operator left right, tail)

private def condition (names : List String) : Read Term := fun tokens => do
  let (left, rest) ← comparison names tokens
  match rest with
  | "||" :: tail => do
    let (right, tail) ← comparison names tail
    return (.binary .or left right, tail)
  | _ => return (left, rest)

private def returning (names : List String) : Read Term := fun tokens => do
  let (_, tokens) ← consume "return" tokens
  let (value, tokens) ← sum names tokens
  let (_, tokens) ← consume ";" tokens
  return (value, tokens)

private def earlyReturn (names : List String) : Read (Term × Term) := fun tokens => do
  let (_, tokens) ← consume "if" tokens
  let (test, tokens) ← condition names tokens
  let (_, tokens) ← consume "{" tokens
  let (value, tokens) ← returning names tokens
  let (_, tokens) ← consume "}" tokens
  return ((test, value), tokens)

private def readFunction (tokens : Tokens) : Option Term := do
  let (_, tokens) ← consume "pub" tokens
  let (_, tokens) ← consume "fn" tokens
  let (_, tokens) ← identifier tokens
  let (_, tokens) ← consume "(" tokens
  let (first, tokens) ← identifier tokens
  let (_, tokens) ← consume ":" tokens
  let (_, tokens) ← consume "i64" tokens
  let (_, tokens) ← consume "," tokens
  let (second, tokens) ← identifier tokens
  let (_, tokens) ← consume ":" tokens
  let (_, tokens) ← consume "i64" tokens
  let (_, tokens) ← consume ")" tokens
  let (_, tokens) ← consume "->" tokens
  let (_, tokens) ← consume "i64" tokens
  let (_, tokens) ← consume "{" tokens
  if first == second then none else
    let names := [first, second]
    let ((initialTest, initialReturn), tokens) ← earlyReturn names tokens
    let (_, tokens) ← consume "let" tokens
    let (binding, tokens) ← identifier tokens
    if names.contains binding then none else
      let (_, tokens) ← consume "=" tokens
      let (value, tokens) ← sum names tokens
      let (_, tokens) ← consume ";" tokens
      let names := binding :: names
      let ((nextTest, nextReturn), tokens) ← earlyReturn names tokens
      let (lastReturn, tokens) ← returning names tokens
      let (_, tokens) ← consume "}" tokens
      if tokens.isEmpty then
        some (.ite initialTest initialReturn (.letE value (.ite nextTest nextReturn lastReturn)))
      else none

def parseSource (bytes : List Nat) : Option Term :=
  if bytes.length ≤ 1024 ∧ bytes.all (fun byte => decide (byte < 128)) = true then do
    let tokens ← lex bytes.length (bytes.map Char.ofNat)
    readFunction tokens
  else none

def runSource (bytes : List Nat) (items size : Int) : Option Value := do
  let term ← parseSource bytes
  FrRustScalar.eval true 6 [.int items, .int size] term

-- This is the fixed term from the scalar proof, not data returned by the reader.
def pageModelTerm : Term :=
  .ite (.binary .or (.binary .lt (.bound 0) (.value (.int 0)))
                     (.binary .le (.bound 1) (.value (.int 0))))
    (.value (.int (-1)))
    (.letE (.binary .div (.bound 0) (.bound 1))
      (.ite (.binary .eq (.binary .rem (.bound 1) (.bound 2)) (.value (.int 0)))
        (.bound 0)
        (.binary .add (.bound 0) (.value (.int 1)))))

def pageModel (items size : Int) : Int :=
  if decide (items < 0) || decide (size ≤ 0) then -1 else
    let quotient := items.tdiv size
    if items.tmod size == 0 then quotient else quotient + 1

end RustPageSource
