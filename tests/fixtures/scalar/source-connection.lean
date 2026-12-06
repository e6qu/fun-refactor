/- A reader for one small, typed Rust fragment. It consumes an entire ASCII file.
   The constructors below give the fragment's operational meaning. There is no
   production parser, extraction result, or benchmark identifier in the input. -/
namespace RustPageSource

open FrPureKernel

private inductive Token where
  | name (spelling : List Nat)
  | integer (magnitude : Nat)
  | kwPub | kwFn | kwI64 | kwIf | kwReturn | kwLet
  | leftParen | rightParen | leftBrace | rightBrace | colon | comma | semicolon
  | assign | plus | minus | divide | remainder | less | lessEqual | equal | or | arrow
  deriving BEq

private abbrev Names := List (List Nat)
private abbrev Tokens := List Token
private abbrev Read (α : Type) := Tokens → Option (α × Tokens)

private def digit (byte : Nat) : Bool := decide (48 ≤ byte ∧ byte ≤ 57)

private def letter (byte : Nat) : Bool :=
  decide ((65 ≤ byte ∧ byte ≤ 90) ∨ (97 ≤ byte ∧ byte ≤ 122))

private def wordByte (byte : Nat) : Bool := letter byte || digit byte || byte == 95

private def wordTail : List Nat → List Nat × List Nat
  | [] => ([], [])
  | byte :: tail =>
    if wordByte byte then
      let (word, rest) := wordTail tail
      (byte :: word, rest)
    else ([], byte :: tail)

-- Use byte lists and natural numbers so Lean can reduce the reader in the kernel.
private def wordToken : List Nat → Option Token
  | [112, 117, 98] => some .kwPub        -- pub
  | [102, 110] => some .kwFn             -- fn
  | [105, 54, 52] => some .kwI64         -- i64
  | [105, 102] => some .kwIf             -- if
  | [114, 101, 116, 117, 114, 110] => some .kwReturn
  | [108, 101, 116] => some .kwLet       -- let
  | first :: rest =>
    let bytes := first :: rest
    if letter first then some (.name bytes)
    else if bytes.all digit then
      some (.integer (bytes.foldl (fun value byte => value * 10 + (byte - 48)) 0))
    else none
  | [] => none

private def punctuation : Nat → Option Token
  | 40 => some .leftParen
  | 41 => some .rightParen
  | 123 => some .leftBrace
  | 125 => some .rightBrace
  | 58 => some .colon
  | 44 => some .comma
  | 59 => some .semicolon
  | 61 => some .assign
  | 43 => some .plus
  | 45 => some .minus
  | 47 => some .divide
  | 37 => some .remainder
  | 60 => some .less
  | _ => none

private def lex : Nat → List Nat → Option Tokens
  | _, [] => some []
  | 0, _ => none
  | fuel + 1, byte :: tail =>
    if [32, 9, 13, 10].contains byte then lex fuel tail
    else if wordByte byte then do
      let (word, rest) := wordTail tail
      let token ← wordToken (byte :: word)
      let rest ← lex fuel rest
      return token :: rest
    else
      match byte, tail with
      | 60, 61 :: rest => (lex fuel rest).map (fun tokens => .lessEqual :: tokens)
      | 61, 61 :: rest => (lex fuel rest).map (fun tokens => .equal :: tokens)
      | 124, 124 :: rest => (lex fuel rest).map (fun tokens => .or :: tokens)
      | 45, 62 :: rest => (lex fuel rest).map (fun tokens => .arrow :: tokens)
      | 47, 47 :: _ | 47, 42 :: _ => none
      | _, _ => do
        let token ← punctuation byte
        let rest ← lex fuel tail
        return token :: rest

private def consume (expected : Token) : Read Unit
  | token :: rest => if token == expected then some ((), rest) else none
  | [] => none

private def identifier : Read (List Nat)
  | .name spelling :: rest => some (spelling, rest)
  | _ => none

private def boundIndex (name : List Nat) : Names → Option Nat
  | [] => none
  | head :: tail => if head == name then some 0 else (boundIndex name tail).map Nat.succ

private def atom (names : Names) : Read Term
  | .minus :: .integer amount :: rest =>
    if amount ≤ 9223372036854775808 then some (.value (.int (-Int.ofNat amount)), rest) else none
  | .integer amount :: rest =>
    if amount ≤ 9223372036854775807 then some (.value (.int (Int.ofNat amount)), rest) else none
  | .name name :: rest => (boundIndex name names).map (fun index => (.bound index, rest))
  | _ => none

-- Each precedence level admits at most one operator. Anything larger is refused.
private def product (names : Names) : Read Term := fun tokens => do
  let (left, rest) ← atom names tokens
  match rest with
  | .divide :: tail => do
    let (right, tail) ← atom names tail
    return (.binary .div left right, tail)
  | .remainder :: tail => do
    let (right, tail) ← atom names tail
    return (.binary .rem left right, tail)
  | _ => return (left, rest)

private def sum (names : Names) : Read Term := fun tokens => do
  let (left, rest) ← product names tokens
  match rest with
  | .plus :: tail => do
    let (right, tail) ← product names tail
    return (.binary .add left right, tail)
  | .minus :: tail => do
    let (right, tail) ← product names tail
    return (.binary .sub left right, tail)
  | _ => return (left, rest)

private def comparisonOperator : Token → Option Operator
  | .less => some .lt
  | .lessEqual => some .le
  | .equal => some .eq
  | _ => none

private def comparison (names : Names) : Read Term := fun tokens => do
  let (left, rest) ← sum names tokens
  let operatorToken :: tail := rest | none
  let operator ← comparisonOperator operatorToken
  let (right, tail) ← sum names tail
  return (.binary operator left right, tail)

private def condition (names : Names) : Read Term := fun tokens => do
  let (left, rest) ← comparison names tokens
  match rest with
  | .or :: tail => do
    let (right, tail) ← comparison names tail
    return (.binary .or left right, tail)
  | _ => return (left, rest)

private def returning (names : Names) : Read Term := fun tokens => do
  let (_, tokens) ← consume .kwReturn tokens
  let (value, tokens) ← sum names tokens
  let (_, tokens) ← consume .semicolon tokens
  return (value, tokens)

private def earlyReturn (names : Names) : Read (Term × Term) := fun tokens => do
  let (_, tokens) ← consume .kwIf tokens
  let (test, tokens) ← condition names tokens
  let (_, tokens) ← consume .leftBrace tokens
  let (value, tokens) ← returning names tokens
  let (_, tokens) ← consume .rightBrace tokens
  return ((test, value), tokens)

private def afterBinding (names : Names) : Read Term := fun tokens => do
  match tokens with
  | .kwIf :: _ =>
    let ((test, yes), tokens) ← earlyReturn names tokens
    let (no, tokens) ← returning names tokens
    return (.ite test yes no, tokens)
  | _ => returning names tokens

private def readFunction (tokens : Tokens) : Option Term := do
  let (_, tokens) ← consume .kwPub tokens
  let (_, tokens) ← consume .kwFn tokens
  let (_, tokens) ← identifier tokens
  let (_, tokens) ← consume .leftParen tokens
  let (first, tokens) ← identifier tokens
  let (_, tokens) ← consume .colon tokens
  let (_, tokens) ← consume .kwI64 tokens
  let (_, tokens) ← consume .comma tokens
  let (second, tokens) ← identifier tokens
  let (_, tokens) ← consume .colon tokens
  let (_, tokens) ← consume .kwI64 tokens
  let (_, tokens) ← consume .rightParen tokens
  let (_, tokens) ← consume .arrow tokens
  let (_, tokens) ← consume .kwI64 tokens
  let (_, tokens) ← consume .leftBrace tokens
  if first == second then none else
    let names := [first, second]
    let ((initialTest, initialReturn), tokens) ← earlyReturn names tokens
    let (_, tokens) ← consume .kwLet tokens
    let (binding, tokens) ← identifier tokens
    if names.contains binding then none else
      let (_, tokens) ← consume .assign tokens
      let (value, tokens) ← sum names tokens
      let (_, tokens) ← consume .semicolon tokens
      let (rest, tokens) ← afterBinding (binding :: names) tokens
      let (_, tokens) ← consume .rightBrace tokens
      if tokens.isEmpty then some (.ite initialTest initialReturn (.letE value rest)) else none

def parseSource (bytes : List Nat) : Option Term :=
  if bytes.length ≤ 1024 then do
    let tokens ← lex bytes.length bytes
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
