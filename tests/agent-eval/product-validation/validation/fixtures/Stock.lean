import Std

namespace Warehouse.Stock

def remaining (capacity used : Nat) : Nat := capacity - used

theorem empty_capacity (used : Nat) : remaining 0 used = 0 := by
  simp [remaining]

theorem remaining_bounds (capacity used : Nat) :
    remaining capacity used ≤ capacity ∧
    (used ≤ capacity → used + remaining capacity used = capacity) ∧
    (capacity ≤ used → remaining capacity used = 0) ∧
    remaining capacity (used + remaining capacity used) = 0 := by
  -- fr:proof-begin capacity-proof
  sorry
  -- fr:proof-end capacity-proof

end Warehouse.Stock
