namespace RustPageSource

open FrPureKernel

private def lastPageGuard : Term :=
  .binary .or (.binary .le (.bound 0) (.value (.int 0)))
              (.binary .le (.bound 1) (.value (.int 0)))

private def lastPageTerm : Term :=
  .ite lastPageGuard (.value (.int (-1)))
    (.letE (.binary .sub (.bound 0) (.value (.int 1)))
      (.binary .div (.bound 0) (.bound 2)))

theorem lastPageSourceTerm : parseSource sourceBytes = some lastPageTerm := by rfl

theorem lastPageSourceBehavior (items size : Int)
    (hi : -9223372036854775808 ≤ items ∧ items ≤ 9223372036854775807)
    (hs : -9223372036854775808 ≤ size ∧ size ≤ 9223372036854775807) :
    ∃ result, runSource sourceBytes items size = some (.int result) ∧
      LastPageIndexSpec items size result := by
  let env : List Value := [.int items, .int size]
  have guard : FrRustScalar.eval true 5 env lastPageGuard =
      some (.bool (decide (items ≤ 0) || decide (size ≤ 0))) := by
    apply FrRustScalar.disjunction <;> rfl
  unfold runSource
  rw [lastPageSourceTerm]
  change ∃ result, FrRustScalar.eval true 6 env lastPageTerm = some (.int result) ∧
    LastPageIndexSpec items size result
  unfold lastPageTerm
  by_cases invalid : items ≤ 0 ∨ size ≤ 0
  · have selected : FrRustScalar.eval true 5 env lastPageGuard = some (.bool true) := by
      rw [guard]
      rcases invalid with h | h <;> simp [h]
    refine ⟨-1, ?_, ?_⟩
    · rw [FrRustScalar.branch_true selected] <;> rfl
    · simp [LastPageIndexSpec, invalid]
  · have hiPos : 0 < items := by omega
    have hsPos : 0 < size := by omega
    have selected : FrRustScalar.eval true 5 env lastPageGuard = some (.bool false) := by
      rw [guard]
      simp [show ¬items ≤ 0 by omega, show ¬size ≤ 0 by omega]
    let last := items - 1
    let result := last.tdiv size
    have lastNonneg : 0 ≤ last := by dsimp [last]; omega
    have lastMin : -9223372036854775808 ≤ last := by omega
    have lastMax : last ≤ 9223372036854775807 := by dsimp [last]; omega
    have resultNonneg : 0 ≤ result := Int.tdiv_nonneg lastNonneg (by omega)
    have resultLe : result ≤ last := Int.tdiv_le_self size lastNonneg
    have resultMin : -9223372036854775808 ≤ result := by omega
    have resultMax : result ≤ 9223372036854775807 := by omega
    refine ⟨result, ?_, ?_⟩
    · rw [FrRustScalar.branch_false selected]
      have subtract : FrRustScalar.eval true 4 env (.binary .sub (.bound 0) (.value (.int 1))) =
          some (.int last) := by
        change FrRustScalar.checked true last = some (.int last)
        simp [FrRustScalar.checked, FrRustScalar.minimum, FrRustScalar.maximum, lastMin, lastMax]
      rw [FrRustScalar.binding_checked subtract]
      change FrRustScalar.applyOperator true .div (.int last) (.int size) = some (.int result)
      have nonzero : size ≠ 0 := by omega
      have notMin : last ≠ -9223372036854775808 := by omega
      have bounded : FrRustScalar.checked true result = some (.int result) := by
        simp [FrRustScalar.checked, FrRustScalar.minimum, FrRustScalar.maximum, resultMin, resultMax]
      simpa [FrRustScalar.applyOperator, FrRustScalar.minimum, nonzero, notMin, result] using bounded
    · unfold LastPageIndexSpec
      rw [if_neg invalid]
      have parts : size * result + last.tmod size = items - 1 :=
        Int.mul_tdiv_add_tmod last size
      have remainderNonneg : 0 ≤ last.tmod size := Int.tmod_nonneg size lastNonneg
      have remainderLt : last.tmod size < size := Int.tmod_lt_of_pos last hsPos
      refine ⟨resultNonneg, ?_, ?_⟩
      · omega
      · rw [Int.mul_add, Int.mul_one]
        omega

#print axioms lastPageSourceBehavior

end RustPageSource
