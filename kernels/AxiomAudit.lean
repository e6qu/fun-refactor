import Lean
import FrKernels.Adoption
import FrKernels.AgentContext
import FrKernels.AgentDiscovery
import FrKernels.AgentGuide
import FrKernels.AgentIntent
import FrKernels.AgentSession
import FrKernels.Author
import FrKernels.Checks
import FrKernels.Correspondence
import FrKernels.Digest
import FrKernels.DisclosedEdit
import FrKernels.DisclosedIrEdit
import FrKernels.Disclosure
import FrKernels.Edit
import FrKernels.EditPlan
import FrKernels.Flow
import FrKernels.FormalPlan
import FrKernels.Git
import FrKernels.History
import FrKernels.HostRecovery
import FrKernels.IntentActions
import FrKernels.Investigation
import FrKernels.MemoryHistory
import FrKernels.Patch
import FrKernels.Position
import FrKernels.Project
import FrKernels.ProjectIdentity
import FrKernels.PureKernel
import FrKernels.SemanticIntent
import FrKernels.Source
import FrKernels.Surface
import FrKernels.TaskChange
import FrKernels.Technology
import FrKernels.Workflow
import FrKernels.Workspace

/-!
Every declaration in the kernels may rest on Lean's three standard axioms.
`bv_decide` also trusts compiled code, as the banned native decision tactic does, so
each claim proved with it appears by name below. A new name here needs a reviewer's agreement.
-/

open Lean

def standardAxioms : List Name := [``propext, ``Classical.choice, ``Quot.sound]

def compiledCodeAxioms : List Name := [``Lean.ofReduceBool, ``Lean.trustCompiler]

def claimsThatTrustCompiledCode : List Name := [
  `FrKernels.Patch.git_mode_equal_iff_owner_execute_equal,
  `FrKernels.Patch.git_mode_projection_is_idempotent,
  `FrKernels.Patch.mode_change_supported_iff,
  `FrKernels.Patch.reversing_mode_change_preserves_support,
  `FrKernels.Patch.owner_execute_setting_has_requested_bit,
  `FrKernels.Patch.owner_execute_setting_preserves_other_bits,
  `FrKernels.Patch.owner_execute_setting_is_idempotent,
  `FrKernels.Patch.owner_execute_setting_preserves_recorded_mode_bound,
  `FrKernels.Patch.owner_execute_setting_has_requested_git_mode,
  `FrKernels.Patch.owner_execute_setting_is_supported]

partial def axiomsOf (env : Environment) (name : Name) :
    StateM (Std.HashMap Name NameSet) NameSet := do
  if let some known := (← get)[name]? then
    return known
  modify (·.insert name {})
  let some info := env.find? name | return {}
  let mut found : NameSet := {}
  if info matches .axiomInfo _ then
    found := found.insert name
  for used in info.getUsedConstantsAsSet do
    for one in (← axiomsOf env used) do
      found := found.insert one
  modify (·.insert name found)
  return found

run_cmd do
  let env ← getEnv
  let ours := fun (name : Name) =>
    match env.getModuleIdxFor? name with
    | some index => (`FrKernels).isPrefixOf env.header.moduleNames[index.toNat]!
    | none => false
  let mut seen : Std.HashMap Name NameSet := {}
  let mut problems : Array String := #[]
  let mut trusting : NameSet := {}
  for (name, _) in env.constants.map₁ do
    if !ours name then continue
    let (axioms, next) := (axiomsOf env name).run seen
    seen := next
    let extra := axioms.toList.filter (!standardAxioms.contains ·)
    if extra.isEmpty then continue
    if extra.all (compiledCodeAxioms.contains ·) then
      trusting := trusting.insert name
    else
      problems := problems.push s!"{name} rests on {extra}"
  let compiled := fun (name : Name) =>
    (seen.getD name {}).toList.any (compiledCodeAxioms.contains ·)
  let mut direct : NameSet := {}
  for name in trusting do
    if name.isInternalDetail then continue
    let mut pending := #[name]
    let mut visited : NameSet := {}
    let mut found := false
    while !found && !pending.isEmpty do
      let current := pending.back!
      pending := pending.pop
      let some info := env.find? current | continue
      for used in info.getUsedConstantsAsSet do
        if compiledCodeAxioms.contains used then
          found := true
        else if !visited.contains used && compiled used && !(ours used && !used.isInternalDetail) then
          visited := visited.insert used
          pending := pending.push used
    if found then direct := direct.insert name
  for name in direct do
    if !claimsThatTrustCompiledCode.contains name then
      problems := problems.push s!"{name} trusts compiled code and has no entry in the list"
  for name in claimsThatTrustCompiledCode do
    if !direct.contains name then
      problems := problems.push s!"{name} has an entry in the list and no longer trusts compiled code"
  unless problems.isEmpty do
    throwError "kernels: {String.intercalate "\n" problems.toList}"
