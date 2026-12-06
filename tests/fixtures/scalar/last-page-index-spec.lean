namespace RustPageSource

/-- On valid inputs, the result names the zero-based page containing the last
item. The inequalities define the answer without specifying an implementation.
Their products are mathematical integers, not machine operations. -/
def LastPageIndexSpec (items size result : Int) : Prop :=
  if items ≤ 0 ∨ size ≤ 0 then
    result = -1
  else
    0 ≤ result ∧ size * result < items ∧ items ≤ size * (result + 1)

end RustPageSource
